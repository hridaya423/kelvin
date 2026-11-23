// Port of KiCad 10.0.8 common/database/database_connection.cpp, the nanodbc calls: `connection`, `catalog::find_tables`,
// `catalog::find_columns`, `statement`, `result` and `get_info`.
// Forced by ODBC: the ODBC manager of the platform is loaded at run time and called through hand-written declarations of
// the functions that nanodbc uses (with its Unicode option on, as KiCad builds it: the wide calls, two bytes per
// character). The manager is `odbc32.dll` on Windows and unixODBC on Linux and macOS (the same library names as the
// KiCad packages). Kelvin writes no data source and changes no ODBC setting.
// Forced by the drivers: the Microsoft Access text driver stops the process when two threads use it at the same time, so
// one lock covers every call of the manager.

use std::collections::BTreeMap;

pub type Row = BTreeMap<String, String>;

pub use manager::OdbcBackend;

#[cfg(all(test, windows))]
pub use manager::create_database_file;

mod manager {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, MutexGuard, OnceLock};

    use super::Row;
    use crate::database::format_double;

    type Handle = *mut c_void;

    static MANAGER: Mutex<()> = Mutex::new(());

    fn locked() -> MutexGuard<'static, ()> {
        MANAGER.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    const SQL_HANDLE_ENV: i16 = 1;
    const SQL_HANDLE_DBC: i16 = 2;
    const SQL_HANDLE_STMT: i16 = 3;
    const SQL_SUCCESS: i16 = 0;
    const SQL_SUCCESS_WITH_INFO: i16 = 1;
    const SQL_NO_DATA: i16 = 100;
    const SQL_NTS: i16 = -3;
    const SQL_NTSL: i32 = -3;
    const SQL_NULL_DATA: isize = -1;
    const SQL_C_CHAR: i16 = 1;
    const SQL_C_LONG: i16 = 4;
    const SQL_C_DOUBLE: i16 = 8;
    const SQL_C_WCHAR: i16 = -8;
    const SQL_VARCHAR: i16 = 12;
    const SQL_WVARCHAR: i16 = -9;
    const SQL_PARAM_INPUT: i16 = 1;
    const SQL_ATTR_ODBC_VERSION: i32 = 200;
    const SQL_ATTR_LOGIN_TIMEOUT: i32 = 103;
    const SQL_OV_ODBC3: usize = 3;
    const SQL_DRIVER_NOPROMPT: u16 = 0;
    const SQL_IDENTIFIER_QUOTE_CHAR: u16 = 29;

    #[cfg(windows)]
    const LIBRARIES: &[&str] = &["odbc32.dll"];
    #[cfg(target_os = "macos")]
    const LIBRARIES: &[&str] = &["libodbc.2.dylib", "libodbc.dylib", "/opt/homebrew/lib/libodbc.2.dylib", "/usr/local/lib/libodbc.2.dylib"];
    #[cfg(all(unix, not(target_os = "macos")))]
    const LIBRARIES: &[&str] = &["libodbc.so.2", "libodbc.so.1", "libodbc.so"];

    macro_rules! odbc_api {
        ($(fn $name:ident($($argument:ident: $kind:ty),*) -> $result:ty;)*) => {
            #[allow(non_snake_case)]
            struct Api {
                _library: libloading::Library,
                $($name: unsafe extern "system" fn($($kind),*) -> $result,)*
            }

            impl Api {
                #[allow(non_snake_case)]
                fn open(library: libloading::Library) -> Result<Api, String> {
                    $(let $name = *unsafe { library.get::<unsafe extern "system" fn($($kind),*) -> $result>(concat!(stringify!($name), "\0").as_bytes()) }
                        .map_err(|error| format!("The ODBC manager lacks {}: {error}", stringify!($name)))?;)*
                    Ok(Api { $($name,)* _library: library })
                }
            }

            $(
                #[allow(non_snake_case)]
                unsafe fn $name($($argument: $kind),*) -> $result {
                    unsafe { (api().$name)($($argument),*) }
                }
            )*
        };
    }

    odbc_api! {
        fn SQLAllocHandle(handle_type: i16, input: Handle, output: *mut Handle) -> i16;
        fn SQLFreeHandle(handle_type: i16, handle: Handle) -> i16;
        fn SQLSetEnvAttr(env: Handle, attribute: i32, value: *mut c_void, length: i32) -> i16;
        fn SQLSetConnectAttrW(dbc: Handle, attribute: i32, value: *mut c_void, length: i32) -> i16;
        fn SQLDriverConnectW(dbc: Handle, window: *mut c_void, input: *const u16, input_length: i16, output: *mut u16, output_max: i16, output_length: *mut i16, completion: u16) -> i16;
        fn SQLConnectW(dbc: Handle, dsn: *const u16, dsn_length: i16, user: *const u16, user_length: i16, password: *const u16, password_length: i16) -> i16;
        fn SQLDisconnect(dbc: Handle) -> i16;
        fn SQLExecDirectW(statement: Handle, text: *const u16, length: i32) -> i16;
        fn SQLPrepareW(statement: Handle, text: *const u16, length: i32) -> i16;
        fn SQLExecute(statement: Handle) -> i16;
        fn SQLDescribeParam(statement: Handle, number: u16, data_type: *mut i16, size: *mut usize, decimals: *mut i16, nullable: *mut i16) -> i16;
        fn SQLBindParameter(statement: Handle, number: u16, io_type: i16, c_type: i16, sql_type: i16, column_size: usize, decimals: i16, value: *mut c_void, buffer_length: isize, indicator: *mut isize) -> i16;
        fn SQLFetch(statement: Handle) -> i16;
        fn SQLNumResultCols(statement: Handle, count: *mut i16) -> i16;
        fn SQLDescribeColW(statement: Handle, column: u16, name: *mut u16, name_max: i16, name_length: *mut i16, data_type: *mut i16, column_size: *mut usize, decimals: *mut i16, nullable: *mut i16) -> i16;
        fn SQLGetData(statement: Handle, column: u16, c_type: i16, value: *mut c_void, buffer_length: isize, indicator: *mut isize) -> i16;
        fn SQLTablesW(statement: Handle, catalog: *const u16, catalog_length: i16, schema: *const u16, schema_length: i16, table: *const u16, table_length: i16, kind: *const u16, kind_length: i16) -> i16;
        fn SQLColumnsW(statement: Handle, catalog: *const u16, catalog_length: i16, schema: *const u16, schema_length: i16, table: *const u16, table_length: i16, column: *const u16, column_length: i16) -> i16;
        fn SQLGetInfoW(dbc: Handle, info_type: u16, value: *mut c_void, buffer_length: i16, length: *mut i16) -> i16;
        fn SQLGetDiagRecW(handle_type: i16, handle: Handle, record: i16, state: *mut u16, native: *mut i32, message: *mut u16, message_max: i16, message_length: *mut i16) -> i16;
    }

    static API: OnceLock<Result<Api, String>> = OnceLock::new();

    fn load() -> Result<Api, String> {
        let mut failures = Vec::new();
        for name in LIBRARIES {
            #[cfg(windows)]
            let opened = unsafe { libloading::os::windows::Library::load_with_flags(name, 0x0000_0800).map(libloading::Library::from) };
            #[cfg(not(windows))]
            let opened = unsafe { libloading::Library::new(name) };
            match opened {
                Ok(library) => return Api::open(library),
                Err(error) => failures.push(format!("{name}: {error}")),
            }
        }
        Err(format!("No ODBC manager was found ({}). Install unixODBC to use an ODBC data source", failures.join("; ")))
    }

    fn manager() -> Result<&'static Api, String> {
        API.get_or_init(load).as_ref().map_err(String::clone)
    }

    fn api() -> &'static Api {
        manager().expect("a handle exists only after the manager loaded")
    }

    #[cfg(all(test, windows))]
    #[link(name = "odbccp32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn SQLConfigDataSourceW(window: *mut c_void, request: u16, driver: *const u16, attributes: *const u16) -> i32;
    }

    #[cfg(all(test, windows))]
    pub fn create_database_file(driver: &str, attribute: &str) -> bool {
        let _lock = locked();
        let attributes: Vec<u16> = attribute.encode_utf16().chain([0, 0]).collect();
        unsafe { SQLConfigDataSourceW(null_mut(), 1, wide(driver).as_ptr(), attributes.as_ptr()) != 0 }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn succeeded(code: i16) -> bool {
        code == SQL_SUCCESS || code == SQL_SUCCESS_WITH_INFO
    }

    fn diagnostics(handle_type: i16, handle: Handle) -> String {
        let mut messages = Vec::new();
        for record in 1..=8 {
            let mut state = [0u16; 6];
            let mut native = 0i32;
            let mut message = [0u16; 1024];
            let mut length = 0i16;
            let code = unsafe { SQLGetDiagRecW(handle_type, handle, record, state.as_mut_ptr(), &mut native, message.as_mut_ptr(), message.len() as i16, &mut length) };
            if !succeeded(code) {
                break;
            }
            messages.push(String::from_utf16_lossy(&message[..(length.max(0) as usize).min(message.len() - 1)]));
        }
        if messages.is_empty() { "The ODBC manager gave no message".to_string() } else { messages.join("; ") }
    }

    fn check(code: i16, handle_type: i16, handle: Handle) -> Result<(), String> {
        if succeeded(code) { Ok(()) } else { Err(diagnostics(handle_type, handle)) }
    }

    struct Statement {
        handle: Handle,
    }

    impl Drop for Statement {
        fn drop(&mut self) {
            unsafe { SQLFreeHandle(SQL_HANDLE_STMT, self.handle) };
        }
    }

    impl Statement {
        fn new(dbc: Handle) -> Result<Statement, String> {
            let mut handle = null_mut();
            check(unsafe { SQLAllocHandle(SQL_HANDLE_STMT, dbc, &mut handle) }, SQL_HANDLE_DBC, dbc)?;
            Ok(Statement { handle })
        }

        fn checked(&self, code: i16) -> Result<(), String> {
            check(code, SQL_HANDLE_STMT, self.handle)
        }

        fn fetch(&self) -> Result<bool, String> {
            let code = unsafe { SQLFetch(self.handle) };
            if code == SQL_NO_DATA {
                return Ok(false);
            }
            self.checked(code)?;
            Ok(true)
        }

        fn columns(&self) -> Result<Vec<(String, i16)>, String> {
            let mut count = 0i16;
            self.checked(unsafe { SQLNumResultCols(self.handle, &mut count) })?;
            let mut columns = Vec::new();
            for column in 1..=count.max(0) as u16 {
                let mut name = [0u16; 256];
                let (mut length, mut data_type, mut size, mut decimals, mut nullable) = (0i16, 0i16, 0usize, 0i16, 0i16);
                self.checked(unsafe { SQLDescribeColW(self.handle, column, name.as_mut_ptr(), name.len() as i16, &mut length, &mut data_type, &mut size, &mut decimals, &mut nullable) })?;
                columns.push((String::from_utf16_lossy(&name[..(length.max(0) as usize).min(name.len() - 1)]), data_type));
            }
            Ok(columns)
        }

        fn text(&self, column: u16) -> Result<Option<String>, String> {
            let mut units: Vec<u16> = Vec::new();
            loop {
                let mut buffer = [0u16; 2048];
                let mut indicator = 0isize;
                let code = unsafe { SQLGetData(self.handle, column, SQL_C_WCHAR, buffer.as_mut_ptr().cast(), (buffer.len() * 2) as isize, &mut indicator) };
                if code == SQL_NO_DATA {
                    break;
                }
                self.checked(code)?;
                if indicator == SQL_NULL_DATA {
                    return Ok(if units.is_empty() { None } else { Some(String::from_utf16_lossy(&units)) });
                }
                let capacity = buffer.len() - 1;
                let available = if indicator < 0 || indicator as usize / 2 > capacity { capacity } else { indicator as usize / 2 };
                units.extend_from_slice(&buffer[..available]);
                if code != SQL_SUCCESS_WITH_INFO {
                    break;
                }
            }
            Ok(Some(String::from_utf16_lossy(&units)))
        }

        fn double(&self, column: u16) -> Result<Option<f64>, String> {
            let mut value = 0f64;
            let mut indicator = 0isize;
            self.checked(unsafe { SQLGetData(self.handle, column, SQL_C_DOUBLE, (&mut value as *mut f64).cast(), 8, &mut indicator) })?;
            Ok((indicator != SQL_NULL_DATA).then_some(value))
        }

        fn integer(&self, column: u16) -> Result<i32, String> {
            let mut value = 0i32;
            let mut indicator = 0isize;
            self.checked(unsafe { SQLGetData(self.handle, column, SQL_C_LONG, (&mut value as *mut i32).cast(), 4, &mut indicator) })?;
            Ok(value)
        }

        fn rows(&self) -> Result<Vec<Row>, String> {
            let columns = self.columns()?;
            let mut rows = Vec::new();
            while self.fetch()? {
                let mut row = Row::new();
                for (index, (name, data_type)) in columns.iter().enumerate() {
                    let column = index as u16 + 1;
                    let value = if matches!(data_type, 8 | 6 | 7 | 3 | 2) {
                        self.double(column)?.map(format_double).unwrap_or_default()
                    } else {
                        self.text(column)?.unwrap_or_default()
                    };
                    row.insert(name.clone(), value);
                }
                rows.push(row);
            }
            Ok(rows)
        }
    }

    pub struct OdbcBackend {
        env: Handle,
        dbc: Handle,
    }

    unsafe impl Send for OdbcBackend {}

    impl std::fmt::Debug for OdbcBackend {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("OdbcBackend")
        }
    }

    impl Drop for OdbcBackend {
        fn drop(&mut self) {
            let _lock = locked();
            unsafe {
                SQLDisconnect(self.dbc);
                SQLFreeHandle(SQL_HANDLE_DBC, self.dbc);
                SQLFreeHandle(SQL_HANDLE_ENV, self.env);
            }
        }
    }

    impl OdbcBackend {
        pub fn connect(connection_string: &str, dsn: &str, user: &str, password: &str, timeout: i32) -> Result<OdbcBackend, String> {
            manager()?;
            let _lock = locked();
            let mut env = null_mut();
            let code = unsafe { SQLAllocHandle(SQL_HANDLE_ENV, null_mut(), &mut env) };
            if !succeeded(code) {
                return Err("The ODBC manager did not allocate an environment".to_string());
            }
            if let Err(message) = check(unsafe { SQLSetEnvAttr(env, SQL_ATTR_ODBC_VERSION, SQL_OV_ODBC3 as *mut c_void, 0) }, SQL_HANDLE_ENV, env) {
                unsafe { SQLFreeHandle(SQL_HANDLE_ENV, env) };
                return Err(message);
            }
            let mut dbc = null_mut();
            if let Err(message) = check(unsafe { SQLAllocHandle(SQL_HANDLE_DBC, env, &mut dbc) }, SQL_HANDLE_ENV, env) {
                unsafe { SQLFreeHandle(SQL_HANDLE_ENV, env) };
                return Err(message);
            }
            if timeout > 0 {
                unsafe { SQLSetConnectAttrW(dbc, SQL_ATTR_LOGIN_TIMEOUT, timeout as usize as *mut c_void, 0) };
            }
            let code = if connection_string.is_empty() {
                let (dsn, user, password) = (wide(dsn), wide(user), wide(password));
                unsafe { SQLConnectW(dbc, dsn.as_ptr(), SQL_NTS, user.as_ptr(), SQL_NTS, password.as_ptr(), SQL_NTS) }
            } else {
                let text = wide(connection_string);
                let mut output = [0u16; 1024];
                let mut length = 0i16;
                unsafe { SQLDriverConnectW(dbc, null_mut(), text.as_ptr(), SQL_NTS, output.as_mut_ptr(), output.len() as i16, &mut length, SQL_DRIVER_NOPROMPT) }
            };
            if let Err(message) = check(code, SQL_HANDLE_DBC, dbc) {
                unsafe {
                    SQLFreeHandle(SQL_HANDLE_DBC, dbc);
                    SQLFreeHandle(SQL_HANDLE_ENV, env);
                }
                return Err(message);
            }
            let backend = OdbcBackend { env, dbc };
            Ok(backend)
        }

        pub fn find_table(&self, table: &str) -> Result<Option<(String, String)>, String> {
            let _lock = locked();
            let statement = Statement::new(self.dbc)?;
            let table = wide(table);
            statement.checked(unsafe { SQLTablesW(statement.handle, null(), 0, null(), 0, table.as_ptr(), SQL_NTS, null(), 0) })?;
            if !statement.fetch()? {
                return Ok(None);
            }
            let name = statement.text(3)?.unwrap_or_default();
            let kind = statement.text(4)?.unwrap_or_default();
            Ok(Some((name, kind)))
        }

        pub fn columns(&self, table: &str) -> Result<Vec<(String, i32)>, String> {
            let _lock = locked();
            let statement = Statement::new(self.dbc)?;
            let table = wide(table);
            statement.checked(unsafe { SQLColumnsW(statement.handle, null(), 0, null(), 0, table.as_ptr(), SQL_NTS, null(), 0) })?;
            let mut columns = Vec::new();
            while statement.fetch()? {
                columns.push((statement.text(4)?.unwrap_or_default(), statement.integer(5)?));
            }
            Ok(columns)
        }

        #[cfg(test)]
        pub fn execute(&self, query: &str) -> Result<(), String> {
            let _lock = locked();
            let statement = Statement::new(self.dbc)?;
            let text = wide(query);
            statement.checked(unsafe { SQLExecDirectW(statement.handle, text.as_ptr(), SQL_NTSL) })
        }

        pub fn quote_char(&self) -> Option<char> {
            let mut buffer = [0u16; 16];
            let mut length = 0i16;
            let code = unsafe { SQLGetInfoW(self.dbc, SQL_IDENTIFIER_QUOTE_CHAR, buffer.as_mut_ptr().cast(), (buffer.len() * 2) as i16, &mut length) };
            if !succeeded(code) || length <= 0 {
                return None;
            }
            String::from_utf16_lossy(&buffer[..(length as usize / 2).min(buffer.len())]).chars().next().filter(|quote| !quote.is_whitespace())
        }

        pub fn query(&self, query: &str, parameter: Option<&str>) -> Result<Vec<Row>, String> {
            let _lock = locked();
            let statement = Statement::new(self.dbc)?;
            let text = wide(query);
            match parameter {
                None => statement.checked(unsafe { SQLExecDirectW(statement.handle, text.as_ptr(), SQL_NTSL) })?,
                Some(value) => {
                    statement.checked(unsafe { SQLPrepareW(statement.handle, text.as_ptr(), SQL_NTSL) })?;
                    let ascii = value.is_ascii();
                    let mut bytes: Vec<u8> = if ascii { value.as_bytes().to_vec() } else { wide(value)[..value.encode_utf16().count()].iter().flat_map(|unit| unit.to_le_bytes()).collect() };
                    let mut indicator = bytes.len() as isize;
                    let (mut described_type, mut described_size, mut described_scale, mut nullable) = (0i16, 0usize, 0i16, 0i16);
                    let described = succeeded(unsafe { SQLDescribeParam(statement.handle, 1, &mut described_type, &mut described_size, &mut described_scale, &mut nullable) });
                    let (c_type, sql_type, size, scale) = match (ascii, described) {
                        (true, true) => (SQL_C_CHAR, described_type, described_size, described_scale),
                        (true, false) => (SQL_C_CHAR, SQL_VARCHAR, bytes.len().max(1), 0),
                        (false, _) => (SQL_C_WCHAR, SQL_WVARCHAR, 255 * 2, 0),
                    };
                    statement.checked(unsafe { SQLBindParameter(statement.handle, 1, SQL_PARAM_INPUT, c_type, sql_type, size, scale, bytes.as_mut_ptr().cast(), bytes.len() as isize, &mut indicator) })?;
                    statement.checked(unsafe { SQLExecute(statement.handle) })?;
                }
            }
            statement.rows()
        }
    }

}
