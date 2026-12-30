//! md-table-fmt: align pipe Markdown tables with CJK-aware widths and convert CSV/JSON.
//!
//! Pure Rust rewrite (v0.2.0) of the v0.1.0 Python CLI; output is byte-identical
//! to the Python implementation (version string aside).

pub mod cli;
pub mod convert;
pub mod errors;
pub mod table;
pub mod width;

mod csv;
mod helptext;
pub mod json;
mod printable_table;
mod pytext;
mod unicode_tables;

pub const TOOL_NAME: &str = "md-table-fmt";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
