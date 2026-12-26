#[allow(
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    dead_code,
    unsafe_op_in_unsafe_fn,
    clippy::all
)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/bindings.rs"));
}

use std::ffi::{CStr, CString, c_char, c_int};
use std::fmt;
use std::path::Path;
use std::ptr;

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Connection {
    raw: *mut ffi::sqlite3,
}

impl Connection {
    pub fn open(path: impl AsRef<Path>, read_only: bool) -> Result<Self> {
        use std::os::unix::ffi::OsStrExt;

        let path = CString::new(path.as_ref().as_os_str().as_bytes())
            .map_err(|_| Error("path contains NUL".to_string()))?;
        let flags = if read_only {
            ffi::SQLITE_OPEN_READONLY
        } else {
            ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE
        };
        let mut raw = ptr::null_mut();

        let rc =
            unsafe { ffi::sqlite3_open_v2(path.as_ptr(), &mut raw, flags as c_int, ptr::null()) };
        let conn = Self { raw };

        if rc != ffi::SQLITE_OK as c_int {
            return Err(conn.error(rc));
        }

        Ok(conn)
    }

    fn error(&self, rc: c_int) -> Error {
        if self.raw.is_null() {
            return Error(format!("SQLite error code {}", rc));
        }

        let msg = unsafe { CStr::from_ptr(ffi::sqlite3_errmsg(self.raw)) };

        Error(msg.to_string_lossy().into_owned())
    }

    pub fn set_busy_timeout(&mut self, ms: i32) -> Result<()> {
        match unsafe { ffi::sqlite3_busy_timeout(self.raw, ms) } {
            rc if rc == ffi::SQLITE_OK as c_int => Ok(()),
            rc => Err(self.error(rc)),
        }
    }

    pub fn execute(&self, sql: impl AsRef<str>) -> Result<()> {
        let sql = CString::new(sql.as_ref()).map_err(|_| Error("SQL contains NUL".to_string()))?;

        match unsafe {
            ffi::sqlite3_exec(
                self.raw,
                sql.as_ptr(),
                None,
                ptr::null_mut(),
                ptr::null_mut(),
            )
        } {
            rc if rc == ffi::SQLITE_OK as c_int => Ok(()),
            rc => Err(self.error(rc)),
        }
    }

    pub fn prepare(&self, sql: impl AsRef<str>) -> Result<Statement<'_>> {
        let sql = sql.as_ref();
        let mut raw = ptr::null_mut();

        let rc = unsafe {
            ffi::sqlite3_prepare_v2(
                self.raw,
                sql.as_ptr() as *const c_char,
                sql.len() as c_int,
                &mut raw,
                ptr::null_mut(),
            )
        };

        if rc != ffi::SQLITE_OK as c_int {
            return Err(self.error(rc));
        }

        Ok(Statement { db: self, raw })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        unsafe {
            ffi::sqlite3_close(self.raw);
        }
    }
}

pub struct Statement<'a> {
    db: &'a Connection,
    raw: *mut ffi::sqlite3_stmt,
}

impl Statement<'_> {
    /// Advances to the next row. Returns false once there are no more rows.
    pub fn step(&mut self) -> Result<bool> {
        match unsafe { ffi::sqlite3_step(self.raw) } {
            rc if rc == ffi::SQLITE_ROW as c_int => Ok(true),
            rc if rc == ffi::SQLITE_DONE as c_int => Ok(false),
            rc => Err(self.db.error(rc)),
        }
    }

    fn column(&self, name: &str) -> Result<c_int> {
        let count = unsafe { ffi::sqlite3_column_count(self.raw) };

        for i in 0..count {
            let n = unsafe { ffi::sqlite3_column_name(self.raw, i) };

            if !n.is_null() && unsafe { CStr::from_ptr(n) }.to_bytes() == name.as_bytes() {
                return Ok(i);
            }
        }

        Err(Error(format!("no such column: {}", name)))
    }

    fn is_null(&self, col: c_int) -> bool {
        unsafe { ffi::sqlite3_column_type(self.raw, col) == ffi::SQLITE_NULL as c_int }
    }

    pub fn read_i64(&self, name: &str) -> Result<Option<i64>> {
        let col = self.column(name)?;

        Ok(if self.is_null(col) {
            None
        } else {
            Some(unsafe { ffi::sqlite3_column_int64(self.raw, col) })
        })
    }

    pub fn read_text(&self, name: &str) -> Result<Option<String>> {
        let col = self.column(name)?;

        if self.is_null(col) {
            return Ok(None);
        }

        let text = unsafe { ffi::sqlite3_column_text(self.raw, col) };

        if text.is_null() {
            return Err(Error("out of memory".to_string()));
        }

        let len = unsafe { ffi::sqlite3_column_bytes(self.raw, col) } as usize;
        let bytes = unsafe { std::slice::from_raw_parts(text, len) };

        Ok(Some(String::from_utf8_lossy(bytes).into_owned()))
    }

    pub fn read_text_required(&self, name: &str) -> Result<String> {
        self.read_text(name)?
            .ok_or_else(|| Error(format!("unexpected NULL in column {}", name)))
    }
}

impl Drop for Statement<'_> {
    fn drop(&mut self) {
        unsafe {
            ffi::sqlite3_finalize(self.raw);
        }
    }
}
