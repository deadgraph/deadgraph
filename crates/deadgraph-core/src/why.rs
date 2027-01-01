//! `why`: the shortest chain of imports from an entry to a file (SPEC section 10).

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
