//! Project graph: one node per source file, with resolved edges. Owns no
//! Oxc types. Reachability is plain breadth-first search.

use std::collections::{HashMap, VecDeque};

use crate::facts::FileFacts;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Index into `Graph::files`.
    File(usize),
    /// External package (installed or not). `installed` is false when the
    /// package is not in node_modules.
    Package {
        name: String,
        installed: bool,
    },
    Builtin,
    /// A file in the project that is not source code (CSS, JSON, image). Counted as used, never parsed.
    Asset,
    /// Relative or alias path that did not resolve.
    Unresolved,
}

#[derive(Debug, Clone)]
pub struct FileNode {
    pub rel: String,
    /// Index into the package list.
    pub pkg: usize,
    pub facts: FileFacts,
    pub is_test: bool,
    pub is_dts: bool,
    /// Matches a config `ignore` pattern: analysed, but never reported.
    pub ignored: bool,
    /// Specifier string -> target, for every static and dynamic specifier.
    pub resolved: HashMap<String, Target>,
    /// Files reached by dynamic imports with a fixed prefix.
    pub dyn_targets: Vec<usize>,
    /// Has a dynamic import that cannot be resolved statically.
    pub dyn_unknown: bool,
    pub entry_prod: bool,
    pub entry_test: bool,
}

impl FileNode {
    pub fn target(&self, spec: &str) -> Option<&Target> {
        self.resolved.get(spec)
    }
}

#[derive(Debug, Default)]
pub struct Graph {
    pub files: Vec<FileNode>,
    pub index: HashMap<String, usize>,
    /// Successors for reachability: static and dynamic file edges.
    pub succ: Vec<Vec<usize>>,
}

impl Graph {
    pub fn build(files: Vec<FileNode>) -> Graph {
        let index: HashMap<String, usize> = files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.rel.clone(), i))
            .collect();
        let mut succ = Vec::with_capacity(files.len());
        for f in &files {
            let mut out: Vec<usize> = f
                .resolved
                .values()
                .filter_map(|t| match t {
                    Target::File(i) => Some(*i),
                    _ => None,
                })
                .chain(f.dyn_targets.iter().copied())
                .collect();
            out.sort_unstable();
            out.dedup();
            succ.push(out);
        }
        Graph { files, index, succ }
    }

    /// Breadth-first reachability from `seeds` (in the order given). Returns
    /// the alive flags and, for each file, the file it was first reached from.
    pub fn reach(&self, seeds: &[usize]) -> (Vec<bool>, Vec<Option<usize>>) {
        let n = self.files.len();
        let mut alive = vec![false; n];
        let mut parent = vec![None; n];
        let mut queue = VecDeque::new();
        for &s in seeds {
            if !alive[s] {
                alive[s] = true;
                queue.push_back(s);
            }
        }
        while let Some(u) = queue.pop_front() {
            for &v in &self.succ[u] {
                if !alive[v] {
                    alive[v] = true;
                    parent[v] = Some(u);
                    queue.push_back(v);
                }
            }
        }
        (alive, parent)
    }

    /// Shortest chain of files from a seed to `target`, using the parents from `reach`.
    pub fn path_to(parent: &[Option<usize>], alive: &[bool], target: usize) -> Option<Vec<usize>> {
        if !alive[target] {
            return None;
        }
        let mut chain = vec![target];
        let mut cur = target;
        while let Some(p) = parent[cur] {
            chain.push(p);
            cur = p;
            if chain.len() > parent.len() {
                return None;
            }
        }
        chain.reverse();
        Some(chain)
    }
}
