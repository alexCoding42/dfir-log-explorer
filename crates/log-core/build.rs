fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        let include = std::env::var_os("DEP_DUCKDB_INCLUDE").expect("DuckDB include directory");
        println!("cargo:rerun-if-changed=src/private_wal.cpp");
        cc::Build::new()
            .cpp(true)
            // Match the standard used for the bundled DuckDB archive.
            .std("c++11")
            .flag("-isystem")
            .flag(include)
            .file("src/private_wal.cpp")
            .compile("dfir_private_wal");
    }
}
