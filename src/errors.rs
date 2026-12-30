//! Error type used for user-facing failures (exit code 2).

use std::fmt;

/// Invalid input, missing file, bad option, unreadable table, ...
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableFmtError(pub String);

impl TableFmtError {
    pub fn new(message: impl Into<String>) -> TableFmtError {
        TableFmtError(message.into())
    }
}

impl fmt::Display for TableFmtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TableFmtError {}
