//! Owned facts extracted from one source file. Nothing here borrows from
//! the Oxc arena, so the arena is freed right after extraction.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportName {
    Named(String),
    Default,
    Namespace,
}

/// One binding created by an ES import (or a destructured `require`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRec {
    pub from: String,
    pub name: ImportName,
    pub local: String,
    pub type_only: bool,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportKind {
    /// `export const a`, `export { a }`, `export default expr` (local = None).
    Local(Option<String>),
    /// `export { a as b } from 'x'`: exported `b` comes from `name` in `from`.
    ReNamed { from: String, name: String },
    /// `export * as b from 'x'`.
    ReNamespace { from: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportRec {
    /// Exported name, `default` for the default export.
    pub exported: String,
    pub kind: ExportKind,
    pub type_only: bool,
    /// Has `@public` or `deadgraph-ignore` in the comment directly above.
    pub suppressed: bool,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynSpec {
    Static(String),
    /// Template with a fixed prefix and suffix. Matches any file in the
    /// prefix directory; every matching file counts as alive.
    Prefix {
        prefix: String,
        suffix: String,
    },
    /// Cannot be resolved statically.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynRec {
    pub spec: DynSpec,
    pub line: u32,
    pub col: u32,
}

/// A decorator argument, reduced to the shapes the analysis reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Val {
    Ident(String),
    Str(String),
    /// `A.B`
    Member(String),
    Array(Vec<Val>),
    Object(Vec<(String, Val)>),
    Call {
        callee: String,
        args: Vec<Val>,
    },
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoratorFact {
    pub name: String,
    pub args: Vec<Val>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamFact {
    /// Type name of the parameter, for constructor injection.
    pub type_name: Option<String>,
    /// Token from `@Inject(token)`.
    pub inject: Option<Val>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassFact {
    pub name: String,
    pub exported: bool,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub decorators: Vec<DecoratorFact>,
    pub ctor_params: Vec<ParamFact>,
    /// Property injection: `@Inject(token) prop: Type`.
    pub prop_injects: Vec<(Option<String>, Val)>,
    /// Decorators on methods and properties, other than `@Inject`, with their arguments.
    pub member_decorators: Vec<DecoratorFact>,
    /// Has a lifecycle hook such as `onModuleInit`.
    pub lifecycle: bool,
    /// Local name of the call in the heritage clause, as in `class X extends F(Y)`.
    pub extends_call: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileFacts {
    pub rel: String,
    /// Number of syntax errors reported by the parser. Parsing recovers, so
    /// facts are still filled in.
    pub parse_errors: usize,
    /// Set when the file could not be read at all.
    pub read_error: Option<String>,
    /// Every static module specifier (ES import/export-from, `require`), sorted, deduplicated.
    pub specifiers: Vec<String>,
    pub imports: Vec<ImportRec>,
    pub exports: Vec<ExportRec>,
    /// `export * from 'x'`
    pub stars: Vec<String>,
    pub dynamic: Vec<DynRec>,
    /// Static member accesses on namespace imports: `(namespace local, member)`.
    pub ns_members: Vec<(String, String)>,
    /// Namespace imports used other than as `ns.member`: every export is then used.
    pub ns_escaped: Vec<String>,
    /// Targets of `require('x')`. Their exports count as fully used.
    pub cjs_requires: Vec<String>,
    /// The file writes to `module.exports` or `exports.x`. Export checks are skipped.
    pub cjs_exports: bool,
    /// Root-scope binding name -> references that are not inside an export list.
    pub local_refs: HashMap<String, usize>,
    pub classes: Vec<ClassFact>,
    /// Identifiers passed to `.get(X)`, `.resolve(X)`: used through a runtime lookup.
    pub dynamic_lookups: Vec<String>,
    /// Arguments of `new DataSource(...)` and `TypeOrmModule.forRoot(...)`, as values.
    pub orm_configs: Vec<Val>,
    /// Top-level `const NAME = 'text'`: `(name, text)`. Used to match injection tokens.
    pub str_consts: Vec<(String, String)>,
}

impl FileFacts {
    pub fn new(rel: &str) -> Self {
        FileFacts {
            rel: rel.to_string(),
            ..Default::default()
        }
    }
}
