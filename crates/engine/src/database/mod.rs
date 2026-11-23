pub mod connection;
pub mod lib_settings;
mod odbc;
pub mod sch_io_database;
#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
mod tests_odbc;
#[cfg(all(test, windows))]
mod tests_odbc_files;

use std::fmt;

pub(crate) use connection::format_double;

#[derive(Debug, Clone, PartialEq)]
pub struct IoError(pub String);

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IoError {}
