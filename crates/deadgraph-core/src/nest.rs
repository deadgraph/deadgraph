//! NestJS dependency-injection analysis (SPEC section 9). Filled in during Phase 5/6.
use crate::graph::Graph;
use crate::issue::Issue;
use crate::manifest::Package;

/// Detection from package.json: the project depends on `@nestjs/core`.
pub fn detect(packages: &[Package]) -> bool {
    packages.iter().any(|p| {
        ["dependencies", "devDependencies"]
            .iter()
            .any(|k| p.json.get(*k).and_then(|v| v.get("@nestjs/core")).is_some())
    })
}

pub struct NestOutput {
    pub issues: Vec<Issue>,
    pub warnings: Vec<String>,
}

pub fn analyze(_g: &Graph, _alive_prod: &[bool], _alive_all: &[bool]) -> NestOutput {
    NestOutput {
        issues: vec![],
        warnings: vec![],
    }
}
