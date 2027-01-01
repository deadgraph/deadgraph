//! Resolver adapter. Wraps `oxc_resolver` and classifies the result.

use std::path::{Path, PathBuf};

use oxc_resolver::{ResolveOptions, Resolver, TsconfigDiscovery};

/// Node.js built-in module names, without the `node:` prefix.
pub const BUILTINS: &[&str] = &[
    "assert",
    "assert/strict",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "fs/promises",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "path/posix",
    "path/win32",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "readline/promises",
    "repl",
    "stream",
    "stream/promises",
    "stream/web",
    "string_decoder",
    "sys",
    "timers",
    "timers/promises",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "util/types",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
    "test",
];

pub fn is_builtin(spec: &str) -> bool {
    if let Some(rest) = spec.strip_prefix("node:") {
        return !rest.is_empty();
    }
    BUILTINS.contains(&spec)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// A file inside the project. Absolute path, canonical.
    File(PathBuf),
    /// A bare package name (`@scope/name`), resolved outside the project or not at all.
    Package { name: String, installed: bool },
    /// A Node built-in.
    Builtin,
    /// A relative or alias path that did not resolve.
    Unresolved,
}

pub struct Resolve {
    inner: Resolver,
    root: PathBuf,
}

impl Resolve {
    pub fn new(root: &Path) -> Self {
        let options = ResolveOptions {
            extensions: [
                ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs", ".json", ".node",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect(),
            extension_alias: vec![
                // The runtime file comes first, so a `foo.js` that ships beside `foo.d.ts`
                // keeps the JavaScript alive. The declaration is a fallback for a `.js`
                // specifier with no JavaScript file (`./errors.js` -> `errors.d.ts`).
                (
                    ".js".into(),
                    vec![
                        ".ts".into(),
                        ".tsx".into(),
                        ".js".into(),
                        ".jsx".into(),
                        ".d.ts".into(),
                    ],
                ),
                (
                    ".jsx".into(),
                    vec![".tsx".into(), ".jsx".into(), ".d.ts".into()],
                ),
                (
                    ".mjs".into(),
                    vec![".mts".into(), ".mjs".into(), ".d.mts".into()],
                ),
                (
                    ".cjs".into(),
                    vec![".cts".into(), ".cjs".into(), ".d.cts".into()],
                ),
                (
                    ".ts".into(),
                    vec![".ts".into(), ".tsx".into(), ".d.ts".into()],
                ),
            ],
            condition_names: vec![
                "import".into(),
                "require".into(),
                "node".into(),
                "default".into(),
            ],
            main_fields: vec!["main".into(), "module".into()],
            tsconfig: Some(TsconfigDiscovery::Auto),
            builtin_modules: true,
            symlinks: true,
            ..Default::default()
        };
        Resolve {
            inner: Resolver::new(options),
            root: root.to_path_buf(),
        }
    }

    /// Resolves `spec` as imported from the file `from` (absolute path).
    pub fn resolve(&self, from: &Path, spec: &str) -> Resolved {
        if is_builtin(spec) {
            return Resolved::Builtin;
        }
        match self.inner.resolve_file(from, spec) {
            Ok(res) => {
                let p = res.full_path();
                let p = std::fs::canonicalize(&p).unwrap_or(p);
                if p.starts_with(&self.root)
                    && !p.components().any(|c| c.as_os_str() == "node_modules")
                {
                    return Resolved::File(p);
                }
                // Resolved through node_modules: an installed package, or a
                // workspace symlink. Workspace sources are mapped by the caller.
                Resolved::Package {
                    name: package_name(spec),
                    installed: true,
                }
            }
            Err(_) => {
                if is_bare(spec) {
                    Resolved::Package {
                        name: package_name(spec),
                        installed: false,
                    }
                } else {
                    Resolved::Unresolved
                }
            }
        }
    }
}

/// True for `pkg`, `@scope/pkg`, `pkg/sub`. False for relative, absolute and `#imports`.
pub fn is_bare(spec: &str) -> bool {
    !(spec.starts_with('.') || spec.starts_with('/') || spec.starts_with('#') || spec.contains(':'))
}

/// `@scope/name/sub` -> `@scope/name`, `name/sub` -> `name`.
pub fn package_name(spec: &str) -> String {
    let mut parts = spec.split('/');
    let first = parts.next().unwrap_or_default();
    if first.starts_with('@') {
        match parts.next() {
            Some(second) => format!("{first}/{second}"),
            None => first.to_string(),
        }
    } else {
        first.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a throwaway project under target/ (git-ignored). node_modules cannot
    /// be committed as a fixture, so this test creates it.
    fn scratch(name: &str) -> PathBuf {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../../target/unit-tmp")
            .join(name);
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn tsconfig_extended_from_an_installed_package_supplies_paths() {
        let root = scratch("extends-from-package").canonicalize().unwrap();
        // The shared config lives in node_modules and points its paths back to src/.
        write(
            &root.join("node_modules/@tsconfig/base/tsconfig.json"),
            r#"{ "compilerOptions": { "baseUrl": ".", "paths": { "@ext/*": ["../../../src/ext/*"] } } }"#,
        );
        write(
            &root.join("tsconfig.json"),
            r#"{ "extends": "@tsconfig/base/tsconfig.json" }"#,
        );
        write(&root.join("src/ext/thing.ts"), "export const thing = 1;\n");
        write(
            &root.join("src/index.ts"),
            "import { thing } from '@ext/thing';\n",
        );

        let resolver = Resolve::new(&root);
        let got = resolver.resolve(&root.join("src/index.ts"), "@ext/thing");
        assert_eq!(got, Resolved::File(root.join("src/ext/thing.ts")));
    }

    #[test]
    fn node_builtins_with_and_without_prefix() {
        assert!(is_builtin("fs"));
        assert!(is_builtin("node:fs"));
        assert!(is_builtin("fs/promises"));
        assert!(!is_builtin("node:"));
        assert!(!is_builtin("fs-extra"));
    }

    #[test]
    fn package_name_keeps_scope() {
        assert_eq!(package_name("@scope/pkg/sub/file"), "@scope/pkg");
        assert_eq!(package_name("pkg/sub"), "pkg");
        assert_eq!(package_name("pkg"), "pkg");
    }
}
