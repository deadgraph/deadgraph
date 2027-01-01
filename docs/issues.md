# Issue codes

Each code has a confidence: `high`, `medium` or `low`. `low` issues are hidden by
default (`minConfidence` is `medium`) and are counted in `hidden_low`.

`deadgraph explain <code>` prints the short version of this page.

## unused-file

No entry point reaches this file through imports, exports or configuration.

- Check the path with `deadgraph why <file>`.
- If the file is loaded by name (a script, a tool input), add it to `entry`.
- Otherwise delete it.
- Confidence is `medium` when a dynamic import in the same folder cannot be
  resolved, because the file may be loaded by it.
- An unused file whose name is an ORM convention (`*.entity.*`, `*.migration.*`,
  `*.subscriber.*`, `prisma/seed.*`, `schema.*` in a `drizzle` folder) is `low`,
  because its loader may not be traced. See [limits](limits.md).

## unused-export

An export that no reachable file imports or re-exports. Exports of entry files
and of test files are not reported.

- Delete it, or mark it `@public` if it is part of a library's API.
- `deadgraph why <file>:<name>` shows whether it is reached.

## unnecessary-export

The export is used only inside its own file. Remove the `export` keyword. Default
severity is `warn`.

## unused-type-export

An exported type or interface that nothing imports. Delete it, or remove the
`export` keyword if it is used inside the file.

## test-only

Production code never reaches this file, but test files do. Move the code into
the tests, or delete it. Default severity is `warn`. Only non-test files get this code.

## unused-dependency

A package is listed in `package.json` but no source file imports it and no script
runs it. Remove it. If a tool is loaded by configuration, add it to
`ignoreDependencies` with a reason.

Without `node_modules`, script binaries are mapped to packages by a built-in
table. Those results are `medium` and tagged `no-node-modules`. Install
dependencies and run again for exact results.

## unlisted-dependency

A package is imported but not declared in the nearest `package.json`. Add it to
`dependencies` or `devDependencies`. Relying on a copy hoisted by another package
is a bug.

## unresolved-import

A specifier does not resolve to a file: check the path, the extension, the
`tsconfig` `paths`, and the package `exports`.

## nest-unused-provider

NestJS only. A class or token is registered in a module's `providers`, and nothing
uses it: no constructor injection, no `@Inject`, no `moduleRef.get`, no guard or
interceptor, no lifecycle hook, no framework decorator. A provider that only a
dead provider injects is reported too. The report names the dead one.

Remove it from `providers`. Check the chain first: it may be dead only because of
another dead provider. Rules are in [limits](limits.md#nestjs).

## nest-unused-module-export

NestJS only. A module lists a provider in `exports`, and no other module imports
it. Remove it from `exports`. Not reported for `@Global` modules, or for library
packages that are published.
