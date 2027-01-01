//! Short explanations for `explain <code>`. Each is under 150 tokens (SPEC section 11).

use crate::issue::Code;

pub fn text(code: Code) -> &'static str {
    match code {
        Code::UnusedFile => {
            "unused-file: no entry point reaches this file through imports, exports, or config.\n\
             Check `deadgraph why <file>`. If it is a script or a tool input that is loaded by name, add it to\n\
             \"entry\" in deadgraph.json. Otherwise delete it."
        }
        Code::UnusedExport => {
            "unused-export: an export that no alive file imports or re-exports.\n\
             Check `deadgraph why <file>:<name>`. Delete it, or add \"@public\" in a comment above it if\n\
             it is a public API of a library."
        }
        Code::UnnecessaryExport => {
            "unnecessary-export: used only inside its own file.\n\
             Remove the export keyword. Nothing else changes."
        }
        Code::UnusedTypeExport => {
            "unused-type-export: a type or interface that nothing imports.\n\
             Delete it, or remove the export keyword if it is used inside the file."
        }
        Code::TestOnly => {
            "test-only: code that only test files reach, and production never uses.\n\
             Move it into the test, or delete it if the test does not need it."
        }
        Code::UnusedDependency => {
            "unused-dependency: listed in package.json but never imported or run by a script.\n\
             Remove it. If it is a tool loaded by config, add it to ignoreDependencies with a reason."
        }
        Code::UnlistedDependency => {
            "unlisted-dependency: imported but not declared in the nearest package.json.\n\
             Add it to dependencies or devDependencies. Relying on a hoisted copy is a bug."
        }
        Code::UnresolvedImport => {
            "unresolved-import: the specifier does not resolve to a file.\n\
             Check the path, the file extension, tsconfig paths, and the package exports."
        }
        Code::NestUnusedProvider => {
            "nest-unused-provider: registered in a module's providers, and nothing injects it.\n\
             Remove it from providers. Check the chain: a provider used only by another dead one is also dead."
        }
        Code::NestUnusedModuleExport => {
            "nest-unused-module-export: a module exports a provider that no other module imports.\n\
             Remove it from the exports list of that module."
        }
    }
}
