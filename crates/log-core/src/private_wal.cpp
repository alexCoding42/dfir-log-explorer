#include "duckdb.h"
#include "duckdb/common/exception.hpp"
#include "duckdb/common/local_file_system.hpp"
#include "duckdb/common/path.hpp"
#include "duckdb/common/virtual_file_system.hpp"
#include "duckdb/main/config.hpp"

#include <array>
#include <cerrno>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

namespace {

class PrivateWalFileSystem final : public duckdb::LocalFileSystem {
public:
    explicit PrivateWalFileSystem(const char *database) {
        const auto base = CanonicalizePath(database, nullptr);
        paths = {duckdb::Path::AddSuffixToPath(base, ".wal"),
                 duckdb::Path::AddSuffixToPath(base, ".wal.checkpoint"),
                 duckdb::Path::AddSuffixToPath(base, ".wal.recovery")};
    }

    duckdb::unique_ptr<duckdb::FileHandle> OpenFile(
        const duckdb::string &path, duckdb::FileOpenFlags flags,
        duckdb::optional_ptr<duckdb::FileOpener> opener) override {
        if (path == paths[0] || path == paths[1] || path == paths[2]) {
            const int fd = open(path.c_str(), O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
            if (fd >= 0) {
                struct stat info {};
                const bool valid = fstat(fd, &info) == 0 && S_ISREG(info.st_mode) &&
                                   info.st_uid == geteuid() && info.st_nlink == 1;
                const bool protected_file = valid &&
                    ((info.st_mode & 077) == 0 || fchmod(fd, info.st_mode & 0600) == 0);
                close(fd);
                if (!protected_file) {
                    throw duckdb::IOException("Unable to protect the existing case journal");
                }
            } else if (errno == ENOENT) {
                if (flags.CreateFileIfNotExists() || flags.OverwriteExistingFile()) {
                    // This adds O_EXCL and creates the file with mode 0600, even with inherited ACLs.
                    flags |= duckdb::FileFlags::FILE_FLAGS_PRIVATE;
                }
            } else {
                throw duckdb::IOException("Unable to open the case journal safely");
            }
        }
        return LocalFileSystem::OpenFile(path, flags, opener);
    }

private:
    std::array<duckdb::string, 3> paths;
};

} // namespace

extern "C" bool dfir_configure_private_wal(duckdb_config config, const char *path) noexcept {
    try {
        // DuckDB's C configuration handle owns a DBConfig. The headers and library are pinned together.
        auto &settings = *reinterpret_cast<duckdb::DBConfig *>(config);
        settings.file_system = duckdb::make_uniq<duckdb::VirtualFileSystem>(
            duckdb::make_uniq<PrivateWalFileSystem>(path));
        return true;
    } catch (...) {
        return false;
    }
}
