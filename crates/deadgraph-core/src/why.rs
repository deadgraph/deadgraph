//! `why`: the shortest chain of imports from an entry to a file, and the
//! usage status of an export (SPEC section 10).

use crate::analyze::Analysis;

/// Returns the project-relative files from an entry to `target`, inclusive.
/// `None` when `target` is not a file of the project, or no entry reaches it.
pub fn why(a: &Analysis, target: &str) -> Option<Vec<String>> {
    let idx = a.index_of(target)?;
    if !a.alive_all[idx] {
        return None;
    }
    let mut chain = vec![idx];
    let mut cur = idx;
    while let Some(p) = a.parent[cur] {
        chain.push(p);
        cur = p;
    }
    chain.reverse();
    Some(
        chain
            .into_iter()
            .map(|i| a.graph.files[i].rel.clone())
            .collect(),
    )
}

/// How an export is used, for `why file:export`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportStatus {
    /// Used by code that runs in production.
    Used,
    /// Used only by test files.
    TestOnly,
    /// No alive file uses it.
    Unused,
    /// The file is not reachable from any entry, so the export cannot be used.
    Unreachable,
    /// No such file, or the file does not export this name.
    NotFound,
}

impl ExportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ExportStatus::Used => "used",
            ExportStatus::TestOnly => "test-only",
            ExportStatus::Unused => "unused",
            ExportStatus::Unreachable => "unreachable",
            ExportStatus::NotFound => "not found",
        }
    }
}

/// The chain to the file (as `why`) and the status of the named export.
pub fn why_export(a: &Analysis, file: &str, name: &str) -> (Option<Vec<String>>, ExportStatus) {
    let Some(idx) = a.index_of(file) else {
        return (None, ExportStatus::NotFound);
    };
    let node = &a.graph.files[idx];
    if !node.facts.exports.iter().any(|e| e.exported == name) {
        return (None, ExportStatus::NotFound);
    }
    let chain = why(a, file);
    let status = if !a.alive_all[idx] {
        ExportStatus::Unreachable
    } else if a.usage_prod.is_used(idx, name) {
        ExportStatus::Used
    } else if a.usage_all.is_used(idx, name) {
        ExportStatus::TestOnly
    } else {
        ExportStatus::Unused
    };
    (chain, status)
}
