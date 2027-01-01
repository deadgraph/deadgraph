//! Export usage. Starting from alive importers, follows named imports,
//! namespace accesses, re-exports and `export *` to find which exports are used.
//! This is the symbol-level half of mark-and-sweep (SPEC sections 4 and 9).

use std::collections::{HashSet, VecDeque};

use crate::facts::{DynSpec, ExportKind, ImportName};
use crate::graph::{Graph, Target};

#[derive(Debug, Default)]
pub struct Usage {
    /// (file index, exported name) pairs used by an alive importer.
    pub named: HashSet<(usize, String)>,
    /// Files whose whole export surface is used (escaped namespace, CJS require).
    pub all: Vec<bool>,
}

impl Usage {
    pub fn is_used(&self, file: usize, name: &str) -> bool {
        self.all[file] || self.named.contains(&(file, name.to_string()))
    }
}

#[derive(Debug, Clone)]
enum Work {
    Name(usize, String),
    All(usize),
}

fn file_target(g: &Graph, from: usize, spec: &str) -> Option<usize> {
    match g.files[from].target(spec) {
        Some(Target::File(i)) => Some(*i),
        _ => None,
    }
}

/// Usage of exports, given which files are alive.
/// `entries[f]` marks the files whose exports the package itself publishes. Every
/// export of an entry counts as used, and so does whatever it re-exports.
pub fn compute(g: &Graph, alive: &[bool], entries: &[bool]) -> Usage {
    let n = g.files.len();
    let mut usage = Usage {
        named: HashSet::new(),
        all: vec![false; n],
    };
    let mut queue: VecDeque<Work> = VecDeque::new();

    for f in 0..n {
        if !alive[f] {
            continue;
        }
        if entries[f] {
            queue.push_back(Work::All(f));
        }
        let facts = &g.files[f].facts;
        // A static import() returns the module object to its caller, so every
        // export of the target counts as used (a deliberate choice; see DECISIONS.md).
        for d in &facts.dynamic {
            if let DynSpec::Static(s) = &d.spec
                && let Some(t) = file_target(g, f, s)
            {
                queue.push_back(Work::All(t));
            }
        }
        // A prefix dynamic import can load any matching file, so those files export everything used.
        for &t in &g.files[f].dyn_targets {
            queue.push_back(Work::All(t));
        }
        for imp in &facts.imports {
            let Some(t) = file_target(g, f, &imp.from) else {
                continue;
            };
            match &imp.name {
                ImportName::Named(name) => {
                    if let Some(x) = namespace_of(g, t, name) {
                        // `import { ns } from` a file that does `export * as ns`: precise per member.
                        usage.named.insert((t, name.clone()));
                        if facts.ns_escaped.contains(&imp.local) {
                            queue.push_back(Work::All(x));
                        } else {
                            for (local, member) in &facts.ns_members {
                                if local == &imp.local {
                                    queue.push_back(Work::Name(x, member.clone()));
                                }
                            }
                        }
                    } else {
                        queue.push_back(Work::Name(t, name.clone()));
                    }
                }
                ImportName::Default => queue.push_back(Work::Name(t, "default".into())),
                ImportName::Namespace => {
                    if facts.ns_escaped.contains(&imp.local) {
                        queue.push_back(Work::All(t));
                    } else {
                        for (ns, member) in &facts.ns_members {
                            if ns == &imp.local {
                                queue.push_back(Work::Name(t, member.clone()));
                            }
                        }
                    }
                }
            }
        }
        for spec in &facts.cjs_requires {
            if let Some(t) = file_target(g, f, spec) {
                queue.push_back(Work::All(t));
            }
        }
    }

    let mut all_expanded = vec![false; n];
    while let Some(w) = queue.pop_front() {
        match w {
            Work::All(t) => {
                if usage.all[t] {
                    continue;
                }
                usage.all[t] = true;
                all_expanded[t] = true;
                let facts = &g.files[t].facts;
                for e in &facts.exports {
                    // Every explicit export counts as used. The named set is filled
                    // lazily by is_used, so only re-export sources need work here.
                    match &e.kind {
                        ExportKind::ReNamed { from, name } => {
                            if let Some(x) = file_target(g, t, from) {
                                queue.push_back(Work::Name(x, name.clone()));
                            }
                        }
                        ExportKind::ReNamespace { from } => {
                            if let Some(x) = file_target(g, t, from) {
                                queue.push_back(Work::All(x));
                            }
                        }
                        ExportKind::Local(Some(local)) => {
                            if let Some(w) = import_binding(g, t, local) {
                                queue.push_back(w);
                            }
                        }
                        ExportKind::Local(None) => {}
                    }
                }
                for s in &facts.stars {
                    if let Some(x) = file_target(g, t, s) {
                        queue.push_back(Work::All(x));
                    }
                }
            }
            Work::Name(t, name) => {
                if !usage.named.insert((t, name.clone())) {
                    continue;
                }
                let facts = &g.files[t].facts;
                match facts.exports.iter().find(|e| e.exported == name) {
                    Some(e) => match &e.kind {
                        ExportKind::ReNamed { from, name: inner } => {
                            if let Some(x) = file_target(g, t, from) {
                                queue.push_back(Work::Name(x, inner.clone()));
                            }
                        }
                        ExportKind::ReNamespace { from } => {
                            if let Some(x) = file_target(g, t, from) {
                                queue.push_back(Work::All(x));
                            }
                        }
                        ExportKind::Local(Some(local)) => {
                            if let Some(w) = import_binding(g, t, local) {
                                queue.push_back(w);
                            }
                        }
                        ExportKind::Local(None) => {}
                    },
                    None => {
                        // Not an explicit export: it may come through `export *`.
                        for s in &facts.stars {
                            if let Some(x) = file_target(g, t, s) {
                                queue.push_back(Work::Name(x, name.clone()));
                            }
                        }
                    }
                }
            }
        }
    }
    usage
}

/// If export `name` of file `t` is `export * as name from 'x'`, returns the file of `x`.
fn namespace_of(g: &Graph, t: usize, name: &str) -> Option<usize> {
    let e = g.files[t]
        .facts
        .exports
        .iter()
        .find(|e| e.exported == name)?;
    match &e.kind {
        ExportKind::ReNamespace { from } => file_target(g, t, from),
        _ => None,
    }
}

/// `import { a } from 'x'` followed by `export { a }` re-exports `a` from `x`.
fn import_binding(g: &Graph, file: usize, local: &str) -> Option<Work> {
    let imp = g.files[file]
        .facts
        .imports
        .iter()
        .find(|i| i.local == local)?;
    let t = file_target(g, file, &imp.from)?;
    match &imp.name {
        ImportName::Named(n) => Some(Work::Name(t, n.clone())),
        ImportName::Default => Some(Work::Name(t, "default".into())),
        ImportName::Namespace => Some(Work::All(t)),
    }
}
