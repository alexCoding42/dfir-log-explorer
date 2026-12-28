use crate::EngineError;
#[cfg(not(target_os = "linux"))]
use duckdb::Config;
use duckdb::Connection;
use std::{ops::Deref, path::Path};

pub(crate) struct CaseConnection {
    connection: Connection,
    // Drop the borrowed DuckDB connection before closing its database.
    #[cfg(target_os = "linux")]
    _database: linux::Database,
}

impl CaseConnection {
    pub(crate) fn open(path: &Path) -> Result<Self, EngineError> {
        #[cfg(target_os = "linux")]
        {
            linux::open(path)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let config = Config::default()
                .enable_external_access(false)?
                .max_memory("512MB")?
                .threads(2)?;
            Ok(Self {
                connection: Connection::open_with_flags(path, config)?,
            })
        }
    }
}

impl Deref for CaseConnection {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.connection
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use duckdb::ffi;
    use std::{
        ffi::{c_char, CString},
        os::unix::ffi::OsStrExt,
        ptr,
    };

    unsafe extern "C" {
        fn dfir_configure_private_wal(config: ffi::duckdb_config, path: *const c_char) -> bool;
    }

    struct ConfigHandle(ffi::duckdb_config);

    impl Drop for ConfigHandle {
        fn drop(&mut self) {
            // SAFETY: this handle is owned by ConfigHandle and destroyed once.
            unsafe { ffi::duckdb_destroy_config(&mut self.0) };
        }
    }

    pub(super) struct Database(ffi::duckdb_database);

    // SAFETY: the database moves with its connection and Engine serializes access.
    unsafe impl Send for Database {}

    impl Drop for Database {
        fn drop(&mut self) {
            // SAFETY: the borrowing connection has been dropped.
            unsafe { ffi::duckdb_close(&mut self.0) };
        }
    }

    fn check(state: ffi::duckdb_state, message: Option<String>) -> duckdb::Result<()> {
        if state == ffi::DuckDBSuccess {
            Ok(())
        } else {
            Err(duckdb::Error::DuckDBFailure(
                ffi::Error::new(state),
                message,
            ))
        }
    }

    pub(super) fn open(path: &Path) -> Result<CaseConnection, EngineError> {
        let path = CString::new(path.as_os_str().as_bytes()).map_err(duckdb::Error::from)?;
        let mut config = ConfigHandle(ptr::null_mut());
        let mut raw = ptr::null_mut();
        let mut error = ptr::null_mut();
        // SAFETY: the C strings and out parameters live through the synchronous calls.
        // An opened database remains owned by CaseConnection after the config is destroyed.
        unsafe {
            check(ffi::duckdb_create_config(&mut config.0), None)?;
            for (name, value) in [
                (c"duckdb_api", c"rust"),
                (c"enable_external_access", c"false"),
                (c"max_memory", c"512MB"),
                (c"threads", c"2"),
            ] {
                check(
                    ffi::duckdb_set_config(config.0, name.as_ptr(), value.as_ptr()),
                    None,
                )?;
            }
            if !dfir_configure_private_wal(config.0, path.as_ptr()) {
                return Err(EngineError::CaseUnavailable);
            }
            let state = ffi::duckdb_open_ext(path.as_ptr(), &mut raw, config.0, &mut error);
            let message = ffi::DuckDbString::from_nullable_ptr(error)
                .map(|error| error.to_string_lossy().into_owned());
            check(state, message)?;
            let database = Database(raw);
            let connection = Connection::open_from_raw(database.0)?;
            Ok(CaseConnection {
                connection,
                _database: database,
            })
        }
    }
}
