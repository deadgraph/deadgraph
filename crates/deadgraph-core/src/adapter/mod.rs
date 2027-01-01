//! The only modules that use Oxc. `parse` turns a file into owned facts,
//! `resolve` turns a specifier into a file path or an external package.
pub mod parse;
pub mod resolve;
