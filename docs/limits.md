# Known limits

This page says what deadgraph does not find, and where its results can be wrong.
Read it before you trust a report.

## What deadgraph will not do

- Change your code. It only reports.
- Find unreachable branches, unused local variables, or unused parameters.
  TypeScript and ESLint do that better.
- Measure runtime behaviour, coverage, or what a function returns.
- Check the types of anything.
- Support Vue, Svelte, Astro or MDX files.
- Load plugins, or read config files written in TypeScript.
- Run as a server or use the Model Context Protocol. The interface is the CLI.

## Kinds of dead code that are not reported

deadgraph reports files, exports, exported types, dependencies, and NestJS
providers and module exports. Other kinds of dead code are not reported, such as
unused class members, unused enum members, and unused function parameters.

## Where results can be wrong

**Dynamic loading.** A file loaded by a name that is computed at run time may be
reported as unused. Three cases are handled:

- A literal `import('./x')` keeps `./x` alive.
- A dynamic import with a fixed prefix keeps every matching file alive.
- A dynamic import with a fully computed name makes the nearby `unused-file`
  issues `medium`, and it is named in the reason.

Plugin loaders that read a folder at run time (`fs.readdirSync` and the like) are
not traced. Put such files in `entry`, or use `ignore`.

**CommonJS.** `require` keeps the whole target file alive. Names used by a `require`
consumer are not traced, so an unused export of a CommonJS file can be missed.
A file with CommonJS writes to `module.exports` or `exports.x` is not checked
for unused exports, because its facts are partial.

**Files with syntax errors.** The parser recovers, so other files still work.
Exports of a file with a syntax error are not reported, and a warning names the file.

**Package resolution without `node_modules`.** Script binaries are mapped to
packages by a built-in table. The table covers common tools only. Those results
are `medium` and tagged `no-node-modules`. Run `npm install` first for exact results.

**Dead importers still count.** A package imported by a dead file still counts as
used. This avoids false "unused dependency" reports, and it means some real unused
packages are not reported.

**Public APIs.** deadgraph cannot see code outside the project. An export that
only outside code uses looks unused. Mark such exports with `@public`, or put them
in `ignoreExports`.

## NestJS

NestJS support is a set of rules, not a full model of the framework:

- A provider is alive only if one of the rules in [issues](issues.md#nest-unused-provider)
  holds. A provider with a decorator deadgraph does not know is treated as alive,
  so some dead providers are missed. This is on purpose.
- A module whose `providers` list is not a static array (spread, a function call,
  or a variable) is skipped, with a warning.
- `nest-unused-module-export` is not reported for `@Global` modules or for packages
  that look like a library (not private, with `main` or `exports`). That check is a
  heuristic.
- TypeORM, Prisma and Drizzle:
  - Fixed glob strings in `new DataSource({...})` and `TypeOrmModule.forRoot({...})`
    are read for `entities`, `migrations` and `subscribers`.
  - `forRootAsync` is read when its `useFactory` returns an object literal: an arrow with an expression body, or a function or arrow with a block body and a top-level `return`. A factory that builds the object in a variable, or calls a helper, is not read. Globs computed at run time are not read.
  - Unused files named as ORM conventions are `low`. Which file names count for Prisma seed
    and Drizzle schema is a choice made in `crates/deadgraph-core/src/orm.rs`, not taken
    from a spec. Those names may not match your project.

## Symbols in the agent report

The agent report shows chains between files, and for NestJS, the provider that a
dead provider depends on. It does not show chains between exports of one file.

## Performance and precision: what was measured

- Speed was measured on synthetic projects of 200, 2,000 and 10,000 files, on one
  container. Knip was faster at 10,000 files. See `bench/results/speed.md`.
- The token cost per item was measured on fixtures and synthetic projects. It has
  not been measured on a task, where an agent reads the report, edits the code, and
  the build and tests are checked.
- The false-positive rate at `high` confidence has not been measured on real
  open-source repositories. The target in the design is at most 5%. Until that
  measurement is done, the target is not a claim.

## Platforms

Only Linux x64 was built and tested. macOS and Windows have not been run. The
package for other platforms is not built. See the status in the [README](../README.md#status).

## Where the rules are recorded

Each decision that the specification left open is listed in `DECISIONS.md`, with
the reason and the choice that makes the fewest false reports.

## Published packages: what the real-package check found

Checked on zod@4.6.7, date-fns@4.4.0, immer@11.2.26, valibot@1.6.0, ts-pattern@5.9.2, superjson@2.2.7, nest-starter@0.0.1 and nestjs-starter-kiit@1.1.0 (`bench/real-projects.js`, with the manual review in `bench/results/real-projects-review.md`).

- **Shipped bundles and shims are `unused-file` false positives.** date-fns ships browser bundles (`cdn.js`, `cdn.min.js`) that are loaded by URL, and type shims (`types.js`). All 209 of its high-confidence `unused-file` issues are of this kind. For a library that publishes these files on purpose, add them to `ignore`.
- **Minified, UMD and production builds shipped beside the main build are `unused-file`** (immer's `immer.production.mjs`, valibot's `index.min.*`, ts-pattern's `index.umd.js`). No `exports` condition names them, so deadgraph reports them as unused. Add them to `ignore` if they are public on purpose.
- **Files that exist only for the repository are reported.** zod ships benchmark sources (`src/v3/benchmarks/*`). They are true for the package, but a repository script may use them.
- **Duplicate builds in a package are `unused-file`.** nestjs-starter-kiit ships a second build in `dist/`, and its start script names a file that is not there. Deadgraph reports the whole duplicate tree as unused, which is correct for the package.
- **`unlisted-dependency` depends on which `package.json` is analysed.** The test imports in a published tarball name packages that it does not list, while the repository lists them under `devDependencies`.
