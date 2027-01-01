<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="deadgraph: dead code reports built for AI agents" width="440">
</picture>

**Dead code reports built for AI agents.**<br>
Trace every file, export, and dependency in any JavaScript or TypeScript project from your entry points, and get a report your agent can act on without burning its context.

![status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-orange)
![built with Rust](https://img.shields.io/badge/built%20with-Rust-555)
![license: MIT (unconfirmed)](https://img.shields.io/badge/license-MIT%20(unconfirmed)-97ca00)

[Get started](#get-started) · [AI agents](#built-for-ai-agents) · [Issue types](#issue-types) · [NestJS](#nestjs) · [Configuration](#configuration) · [CI](#ci) · [Status](#status)

</div>

> [!IMPORTANT]
> deadgraph is **pre-alpha**. It is not published to npm. The code is built and tested on Linux x64 only. macOS and Windows have not been run. See [Status](#status).

## Why deadgraph?

JavaScript and TypeScript projects collect code that nobody uses: old files, forgotten exports, and packages no one imports. Counting references is not enough to find it, because two dead files that import each other both look used.

deadgraph starts from your real entry points and follows every connection. Whatever it cannot reach is dead, including code that exists only to serve other dead code, and each issue comes with the reason.

It works on any JavaScript or TypeScript project: apps, APIs, libraries, CLIs, and monorepos. No framework is required. NestJS gets extra analysis, because its dependency injection connects code that imports do not show.

## Get started

deadgraph is not on npm yet. Build it from source:

```bash
cargo build --release -p deadgraph
./target/release/deadgraph --help
```

To try the npm package locally, build the tarballs and install them from disk (Linux x64 only):

```bash
cargo build --release -p deadgraph --target x86_64-unknown-linux-musl
node packaging/build.js
bash packaging/test/install-test.sh
```

Commands:

| Command | What it does |
|---|---|
| `deadgraph [path]` | Analyse a project. Text output by default. |
| `deadgraph --format agent` | Compact report for coding agents. See below. |
| `deadgraph --format json` | JSON with `schemaVersion`. New fields may be added within the same major version. |
| `deadgraph --format github` | GitHub Actions annotations. |
| `deadgraph init` | Write a suggested `deadgraph.json`. Refuses to overwrite without `--force`. |
| `deadgraph init --agent` | Print a short snippet for `AGENTS.md`. Writes nothing. |
| `deadgraph why <file>` | Show the shortest import chain from an entry, or say that none exists. |
| `deadgraph why <file:export>` | Do the same for one export. |
| `deadgraph explain <code>` | Explain an issue code and how to handle it. |
| `deadgraph baseline` | Record current issues, so later runs report only new ones. |

Useful flags: `--production` (ignore tests), `--min-confidence`, `--code`, `--file`, `--workspace <name or folder>`, `--baseline <file>`, `--threads`, `--timings` (step times on stderr), `--exit-zero`.

## Built for AI agents

This is the real output of `deadgraph --format agent` on `fixtures/agent-format`:

```text
deadgraph/1 issues=5 shown=5 hidden_low=0
unused-file high
 src/jobs-dead.js
 src/models/old.ts
 src/utils/format.ts
unused-export high
 src/utils/date.ts 2 formatLegacyDate ; 3 formatOther
```

- **Grouped.** Each issue code, confidence, and tag is written once per group. Files are listed under it.
- **Line numbers.** Agents read only the lines they need.
- **Bounded.** `--max-tokens` caps the estimated size (default 2000). The output is cut between issues, and ends with `more=N next: --after <key>`. Pages join back into the full report.
- **Chains.** A file that is dead only because a dead file imports it is shown as `< <importer>`.
- **Start small.** `--summary` gives counts by code and folder.
- **Safe to automate.** No prompts, no pager, stable exit codes, one-line errors. Names are escaped, so a file name cannot forge a report line.

**Token cost, measured.** On the benchmark inputs, the cost per reported item was 0.95 to 1.14 times that of Knip's `compact` reporter (threshold in the plan: 1.2). See [`bench/`](bench/README.md). The benchmarks cover fixtures and synthetic projects only. The cost of a whole cleanup task has not been measured, so no token saving over other tools is claimed.

## Issue types

| Code | Meaning |
|---|---|
| `unused-file` | File cannot be reached from any entry point |
| `unused-export` | Export is not used anywhere, including its own file |
| `unnecessary-export` | Export is used only in its own file; the `export` keyword can go |
| `unused-type-export` | Exported type or interface is not used anywhere |
| `test-only` | Code is used by tests but not by production code |
| `unused-dependency` | Package is listed in `package.json` but not used |
| `unlisted-dependency` | Package is imported but not listed in `package.json` |
| `unresolved-import` | Relative or aliased import has no matching target |
| `nest-unused-provider` | NestJS: provider is registered but never used |
| `nest-unused-module-export` | NestJS: module exports a provider that no other module uses |

Each issue has a code, file, line, column, symbol (when there is one), confidence (`high`, `medium`, `low`), and a reason. `low` is hidden by default and only counted.

## NestJS

Turns on when `package.json` contains `@nestjs/core`. Entry points come from `nest-cli.json`, including each monorepo project.

Being listed in `providers` or `exports` is not enough to keep a provider alive. It needs a real use:

- injection by constructor type or `@Inject` (class, string, symbol, or constant), including property injection
- the `inject` array of a live factory, or a `useClass` or `useExisting` target behind a live token
- a lookup with `moduleRef.get(X)` or `app.get(X)`
- a guard, interceptor, pipe, or filter in `@UseGuards` and its siblings, or a global `APP_GUARD`, `APP_INTERCEPTOR`, `APP_PIPE`, or `APP_FILTER`
- a lifecycle hook such as `onModuleInit`
- a decorator the framework calls, such as `@Cron`, `@Interval`, `@OnEvent`, `@Processor`, `@MessagePattern`, or `@EventPattern`
- a decorator deadgraph does not recognise (treated as alive; it does not guess)

A dead provider that only a dead provider injects is reported too, and the report names the dead one (`<`). Modules whose provider list is not static (spread, function call, variable) are skipped with a warning. Export checks skip `@Global` modules and library packages.

ORM setups are read for the files they load (SPEC section 9). In `new DataSource({...})` and `TypeOrmModule.forRoot({...})`, a fixed glob string in `entities`, `migrations` or `subscribers` makes the matching files entries. An unused file named `*.entity.*`, `*.migration.*` or `*.subscriber.*`, or `prisma/seed.*`, or `schema.*` in a `drizzle` folder, is low confidence (hidden by default), because its loader is not traced. Setups built in a factory (`forRootAsync`) and computed globs are not read.

## Configuration

Configuration is optional. `deadgraph init` writes a suggested `deadgraph.json` from what it finds. The file is JSON with comments. Its `$schema` points at the schema in the npm package, so editors can complete keys.

Covered: entry points, project globs, ignored files, ignored dependencies, ignored exports, severity per code (`error`, `warn`, `off`), framework rules, confidence, production mode, and per-workspace overrides.

You can also ignore issues with a comment, or mark a deliberate export with the JSDoc `@public` tag. An ignore entry that matches nothing produces a warning.

## CI

Record a baseline once, and CI fails only on new dead code. Baseline entries use the issue code, file, and symbol, not line numbers, so unrelated edits do not make old issues look new.

```bash
deadgraph baseline                    # writes deadgraph-baseline.json
deadgraph --baseline deadgraph-baseline.json --format github
```

| Exit code | Meaning |
|---|---|
| `0` | No error-level issues |
| `1` | Error-level issues found |
| `2` | Configuration or usage error |
| `3` | Internal error |

## Limitations

deadgraph will not:

- delete or change your code
- find unreachable branches or unused local variables (TypeScript and ESLint do that)
- measure runtime behaviour or test coverage
- support Vue, Svelte, Astro, or MDX
- load plugins or configuration written in TypeScript

Also not yet done:

- symbol-level `<` chains in the agent format. It shows file-level chains only.
- Fully dynamic imports cannot be resolved statically. They are reported as medium-confidence warnings, and affected issues are lowered.

## Status

| Phase | State |
|---|---|
| 0 Feasibility | Done. Findings in `DECISIONS.md`. |
| 1 Core, CLI, test harness | Done, Linux x64. |
| 2 File graph | Done, Linux x64. Windows path handling has not been run. |
| 3 Symbol graph | Done, Linux x64. |
| 4 Dependencies and monorepos | Done, Linux x64. Without `node_modules`, dependency bin names come from a table, and confidence is lowered. |
| 5 Agent interface | Done, Linux x64. |
| 6 NestJS | Done, Linux x64. Each liveness condition has a fixture. |
| 7 npm packaging | Linux x64 tarball built and installed here. Other platforms not built. Not published. |
| 8 Docs, annotations, init, benchmarks | Done, except the task-level benchmark, which has not been run. |

macOS and Windows jobs exist in CI (`.github/workflows/ci.yml`), but their results have not been seen. Publishing needs the owner's decisions: package name, npm scope, copyright holder, and the release itself.

## Documentation

- [Configuration reference](docs/config.md)
- [Issue codes and how to handle them](docs/issues.md)
- [CI and baselines](docs/ci.md)
- [For AI agents](docs/agents.md)
- [Known limits](docs/limits.md)
- [Contributing](CONTRIBUTING.md)

## Built with

Rust, on [Oxc](https://oxc.rs) for parsing, semantic analysis, and module resolution. [oxc_resolver](https://github.com/oxc-project/oxc-resolver) does module resolution.

## License

MIT is the planned licence, and it is not confirmed. The `LICENSE` file has a placeholder for the copyright holder.
