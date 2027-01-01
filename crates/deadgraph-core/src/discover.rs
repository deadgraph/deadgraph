//! File discovery: walk the project, honour `.gitignore`, always skip
//! `node_modules`, `.git` and build output directories.

use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::BTreeSet;
use std::path::Path;

pub const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

pub fn is_source_file(rel: &str) -> bool {
    match rel.rsplit_once('.') {
        Some((_, ext)) => SOURCE_EXTENSIONS.contains(&ext),
        None => false,
    }
}

pub fn build_globs(patterns: &[String]) -> Result<GlobSet, String> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        let pat = p.trim_start_matches("./");
        b.add(Glob::new(pat).map_err(|e| format!("bad glob {p:?}: {e}"))?);
        // A bare directory name also matches everything under it.
        b.add(Glob::new(&format!("{pat}/**")).map_err(|e| format!("bad glob {p:?}: {e}"))?);
    }
    b.build().map_err(|e| e.to_string())
}

/// Lists source files under `root`, as sorted project-relative paths.
/// `output_dirs` are project-relative directories that must be skipped.
pub fn scan(root: &Path, output_dirs: &BTreeSet<String>) -> Vec<String> {
    let mut files = Vec::new();
    let walker = ignore::WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .require_git(false)
        .filter_entry({
            let out = output_dirs.clone();
            let root = root.to_path_buf();
            move |e| {
                let name = e.file_name().to_string_lossy();
                if name == "node_modules" || name == ".git" {
                    return false;
                }
                if let Ok(rel) = e.path().strip_prefix(&root) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    if out
                        .iter()
                        .any(|o| !o.is_empty() && (rel == *o || rel.starts_with(&format!("{o}/"))))
                    {
                        return false;
                    }
                }
                true
            }
        })
        .build();
    for entry in walker.flatten() {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        if let Ok(rel) = entry.path().strip_prefix(root) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if is_source_file(&rel) {
                files.push(rel);
            }
        }
    }
    files.sort();
    files
}
