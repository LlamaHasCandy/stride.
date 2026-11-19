//! Small prepared-statement wrapper over Windows' SQLite library. No SQL string interpolation of user data.
use std::{
    ffi::{CString, c_char, c_int, c_void},
    path::Path,
};
type Raw = *mut c_void;
#[link(name = "winsqlite3")]
unsafe extern "C" {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut Raw,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close_v2(db: Raw) -> c_int;
    fn sqlite3_busy_timeout(db: Raw, ms: c_int) -> c_int;
    fn sqlite3_prepare_v2(
        db: Raw,
        sql: *const c_char,
        n: c_int,
        stmt: *mut Raw,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_finalize(stmt: Raw) -> c_int;
    fn sqlite3_step(stmt: Raw) -> c_int;
    fn sqlite3_bind_blob(
        stmt: Raw,
        index: c_int,
        data: *const c_void,
        n: c_int,
        destructor: Option<unsafe extern "C" fn(*mut c_void)>,
    ) -> c_int;
    #[cfg(test)]
    fn sqlite3_bind_text(stmt: Raw,index:c_int,data:*const c_char,n:c_int,destructor:Option<unsafe extern "C" fn(*mut c_void)>)->c_int;
    fn sqlite3_bind_int64(stmt: Raw, index: c_int, value: i64) -> c_int;
    fn sqlite3_column_blob(stmt: Raw, index: c_int) -> *const c_void;
    fn sqlite3_column_text(stmt: Raw, index: c_int) -> *const c_char;
    fn sqlite3_column_bytes(stmt: Raw, index: c_int) -> c_int;
    fn sqlite3_column_int64(stmt: Raw, index: c_int) -> i64;
    fn sqlite3_backup_init(
        to: Raw,
        to_name: *const c_char,
        from: Raw,
        from_name: *const c_char,
    ) -> Raw;
    fn sqlite3_backup_step(backup: Raw, pages: c_int) -> c_int;
    fn sqlite3_backup_finish(backup: Raw) -> c_int;
}
pub struct Db(Raw);
impl Drop for Db {
    fn drop(&mut self) {
        unsafe {
            sqlite3_close_v2(self.0);
        }
    }
}
pub struct Statement<'a> {
    raw: Raw,
    _db: &'a Db,
}
impl Drop for Statement<'_> {
    fn drop(&mut self) {
        unsafe {
            sqlite3_finalize(self.raw);
        }
    }
}
fn check(code: i32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err("The vault database operation failed. Existing files were preserved.".into())
    }
}
impl Db {
    pub fn open(path: &Path, read_only: bool) -> Result<Self, String> {
        let name = CString::new(path.to_str().ok_or("Invalid database path")?)
            .map_err(|_| "Invalid database path")?;
        let mut db = std::ptr::null_mut();
        let code = unsafe {
            sqlite3_open_v2(
                name.as_ptr(),
                &mut db,
                if read_only { 1 } else { 2 | 4 | 0x10000 },
                std::ptr::null(),
            )
        };
        if code != 0 {
            if !db.is_null() {
                unsafe {
                    sqlite3_close_v2(db);
                }
            }
            return Err(
                "The vault database could not be opened. No replacement was created.".into(),
            );
        }
        unsafe {
            sqlite3_busy_timeout(db, 2000);
        }
        Ok(Self(db))
    }
    pub fn prepare(&self, sql: &str) -> Result<Statement<'_>, String> {
        let sql = CString::new(sql).map_err(|_| "Invalid database statement")?;
        let mut raw = std::ptr::null_mut();
        check(unsafe {
            sqlite3_prepare_v2(self.0, sql.as_ptr(), -1, &mut raw, std::ptr::null_mut())
        })?;
        Ok(Statement { raw, _db: self })
    }
    pub fn exec(&self, sql: &str) -> Result<(), String> {
        self.prepare(sql)?.step().map(|_| ())
    }
    pub fn integer(&self, sql: &str) -> Result<i64, String> {
        let mut q = self.prepare(sql)?;
        if q.step()? {
            Ok(q.integer(0))
        } else {
            Err("Missing vault metadata.".into())
        }
    }
    pub fn backup(&self, path: &Path) -> Result<(), String> {
        if path.exists() {
            return Err("A backup already exists at this location.".into());
        }
        let to = Self::open(path, false)?;
        let main = c"main";
        let backup = unsafe { sqlite3_backup_init(to.0, main.as_ptr(), self.0, main.as_ptr()) };
        if backup.is_null() {
            return Err("Could not start the encrypted vault backup.".into());
        }
        let step = unsafe { sqlite3_backup_step(backup, -1) };
        let finish = unsafe { sqlite3_backup_finish(backup) };
        if step != 101 || finish != 0 {
            return Err("Encrypted backup did not complete.".into());
        }
        Ok(())
    }
}
impl Statement<'_> {
    #[cfg(test)]
    pub fn bind_text(&mut self,index:i32,value:&str)->Result<(),String>{
        let text=CString::new(value).map_err(|_|"Invalid database text")?;
        let transient:Option<unsafe extern "C" fn(*mut c_void)>=unsafe{std::mem::transmute(-1isize)};
        check(unsafe{sqlite3_bind_text(self.raw,index,text.as_ptr(),text.as_bytes().len().try_into().map_err(|_|"Database text is too long")?,transient)})
    }
    pub fn bind_blob(&mut self, index: i32, data: &[u8]) -> Result<(), String> {
        let transient: Option<unsafe extern "C" fn(*mut c_void)> =
            unsafe { std::mem::transmute(-1isize) };
        check(unsafe {
            sqlite3_bind_blob(
                self.raw,
                index,
                data.as_ptr().cast(),
                data.len().try_into().map_err(|_| "Record too large")?,
                transient,
            )
        })
    }
    pub fn bind_int(&mut self, index: i32, value: i64) -> Result<(), String> {
        check(unsafe { sqlite3_bind_int64(self.raw, index, value) })
    }
    pub fn step(&mut self) -> Result<bool, String> {
        match unsafe { sqlite3_step(self.raw) } {
            100 => Ok(true),
            101 => Ok(false),
            _ => Err(
                "The vault database is unavailable or damaged. No records were replaced.".into(),
            ),
        }
    }
    pub fn blob(&self, index: i32) -> Result<Vec<u8>, String> {
        let len = unsafe { sqlite3_column_bytes(self.raw, index) };
        if !(0..=1_048_576).contains(&len) {
            return Err("Invalid encrypted record size.".into());
        }
        let ptr = unsafe { sqlite3_column_blob(self.raw, index) };
        if len == 0 {
            return Ok(vec![]);
        }
        if ptr.is_null() {
            return Err("Invalid encrypted database record.".into());
        }
        Ok(unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len as usize) }.to_vec())
    }
    pub fn integer(&self, index: i32) -> i64 {
        unsafe { sqlite3_column_int64(self.raw, index) }
    }
    pub fn text(&self, index: i32) -> Result<String, String> {
        let ptr = unsafe { sqlite3_column_text(self.raw, index) };
        let len = unsafe { sqlite3_column_bytes(self.raw, index) };
        if ptr.is_null() || !(0..=1_048_576).contains(&len) { return Ok(String::new()); }
        Ok(String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len as usize) }).into_owned())
    }
}
