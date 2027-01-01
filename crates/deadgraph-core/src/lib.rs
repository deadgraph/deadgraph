//! deadgraph analysis library.
//!
//! Only `adapter::parse` and `adapter::resolve` know about Oxc. Everything
//! else works on the owned types in [`facts`] and [`issue`]. The library
//! never prints and never exits the process.
#![forbid(unsafe_code)]

pub mod adapter;
pub mod analyze;
pub mod baseline;
pub mod config;
pub mod deps;
pub mod discover;
pub mod error;
pub mod explain;
pub mod facts;
pub mod graph;
pub mod init;
pub mod issue;
pub mod jsonc;
pub mod manifest;
pub mod nest;
pub mod orm;
pub mod report;
pub mod symbols;
pub mod why;

pub use analyze::{Analysis, Options, analyze};
pub use error::Error;
pub use issue::{Code, Confidence, Issue, Severity};
pub use report::{Visible, visible};
pub use why::{ExportStatus, why, why_export};
