<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
  <img src="assets/logo-light.svg" alt="deadgraph: dead code reports built for AI agents" width="440">
</picture>

**Dead code reports built for AI agents.**<br>
Trace every file, export, and dependency in any JavaScript or TypeScript project from your entry points, and get a report your agent can act on without burning its context.

![status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-orange)
![built with Rust](https://img.shields.io/badge/built%20with-Rust-555)
![platform: Windows, Linux, macOS](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-555)
![license: MIT (planned)](https://img.shields.io/badge/license-MIT%20(planned)-97ca00)

[Get started](#get-started) · [AI agents](#built-for-ai-agents) · [Features](#features) · [Issue types](#issue-types) · [Frameworks](#framework-support) · [Configuration](#configuration) · [CI](#ci) · [Roadmap](#roadmap)

<img src="assets/preview.svg" alt="Design preview of a compact deadgraph agent report listing unused exports, an unused dependency, and an unused file" width="960">

<sub>Design preview. The final output may differ.</sub>

</div>

> [!IMPORTANT]
> deadgraph is in the design stage and **has no usable release yet**. This README describes the planned v1. Nothing has been published to npm.

## Why deadgraph?

JavaScript and TypeScript projects collect code that nobody uses: old files, forgotten exports, and packages no one imports. Counting references is not enough to find it, because two dead files that import each other both look used.

deadgraph is designed to start from your real entry points and follow every connection. Whatever it cannot reach is dead, including code that exists only to serve other dead code, and each issue comes with the reason.

For an AI agent, the report is only part of the cost. Oversized output, extra tool calls, and false positives all use up context. deadgraph aims to lower the **total tokens needed to finish a cleanup**, not just the size of the report.

It is built for any JavaScript or TypeScript project: apps, APIs, libraries, CLIs, and monorepos. No framework is required.

## Get started

Once released, deadgraph will be installed from npm as a prebuilt binary, with no `postinstall` download script. The package name is not final, so install instructions will be added with the first release.

Planned commands:

| Command | What it does |
|---|---|
| `deadgraph` | Analyze the current directory; no config required |
| `deadgraph init` | Generate a suggested config from your project |
| `deadgraph why <file>` | Show the shortest path from an entry point to a file, or say that none exists |
| `deadgraph why <file:export>` | Do the same for a single export |
| `deadgraph explain <code>` | Briefly explain an issue type and how to fix it |
| `deadgraph baseline` | Record existing issues so later runs report only new ones |

## Built for AI agents

Run `deadgraph --format agent` for a compact plain-text report:

```text
deadgraph/1 issues=4 shown=4 hidden_low=2
unused-export high
 src/utils/date.ts 21-34 formatLegacyDate
 src/utils/format.ts 8-12 padLabel < formatLegacyDate
unused-dependency high
 package.json 18 left-pad
unused-file medium near-dynamic-import
 src/jobs/old-sync.ts
```

`padLabel < formatLegacyDate` means `padLabel` is dead because only `formatLegacyDate` uses it, and that is dead too.

- **No repetition.** Issue types, confidence, and reasons are written once per group.
- **Line ranges.** Agents can read just the code they need to change, not the whole file.
- **Bounded output.** `--max-tokens` caps the estimated report size, with the most reliable issues first. `--after` continues where the report stopped.
- **Whole chains in one run.** Code that is dead only because its users are dead is reported together, so agents do not have to delete, rerun, and repeat.
- **Start small.** `--summary` shows counts by issue type and directory.
- **Safe to automate.** No prompts, no pagers, stable exit codes, and one-line errors. File and symbol names are escaped so they cannot forge report lines.

We will publish token savings only with a reproducible benchmark that covers the whole cleanup task.

## Features

- **Works with any JS or TS project.** Handles ESM, CommonJS, JSX, and TSX.
- **Real reachability.** Uses mark-and-sweep from your entry points, so dead files that import each other are still found.
- **Production and test passes.** Separates unused code from code that only tests use.
- **Confidence levels.** Every issue is `high`, `medium`, or `low`. Low-confidence issues are hidden by default and only counted.
- **Monorepo support.** Understands npm, pnpm, Yarn, and Bun workspaces, and resolves internal packages to their source.
- **Framework aware.** Optional analysis for code that imports alone cannot explain, starting with NestJS.
- **Output for people and machines.** Compact agent format, readable text, versioned JSON, and GitHub Actions annotations.
- **Deterministic.** The same project gives the same report, whatever the thread count.

When there is a trade-off, deadgraph prefers **missing an issue over reporting a false one**.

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
| `nest-unused-provider` | NestJS only: provider is registered but never injected |
| `nest-unused-module-export` | NestJS only: module exports a provider that no other module uses |

Each issue includes its code, file, line, column, symbol name (when there is one), confidence, and a short reason.

## Framework support

deadgraph works without any framework. Some frameworks connect code in ways that imports do not show, so deadgraph adds extra analysis when it detects one. Version 1 starts with NestJS.

### NestJS

Turns on automatically when `package.json` contains `@nestjs/core`.

Being listed in a module's `providers` or `exports` is **not** enough to keep a provider alive. It needs a real use, such as:

- Injection through a constructor type, `@Inject`, or the `inject` array of a live factory
- `useClass` or `useExisting` behind a live token
- Lookup through `ModuleRef` or `app.get`
- Use as a guard, interceptor, pipe, or filter, including global tokens such as `APP_GUARD`
- A lifecycle hook such as `onModuleInit`
- A decorator the framework calls, such as `@Cron`, `@OnEvent`, `@Processor`, or `@MessagePattern`

Providers with unrecognized decorators are treated as alive. Modules whose provider list cannot be determined statically are skipped with a warning.

## Configuration

Configuration is optional. It will be a single JSON file that allows comments, with a JSON Schema for editor completion, covering:

- Entry points and project scope
- Ignored files, dependencies, and exports
- Severity for each issue type: `error`, `warn`, or `off`
- Framework support on or off
- Overrides for each workspace

You can also ignore issues with code comments, or mark intentional exports with the JSDoc `@public` tag. Ignore entries that no longer match anything produce a warning.

## CI

Record a baseline once, and CI fails only on **new** dead code. Baseline entries use the issue code, path, and symbol name rather than line numbers, so unrelated edits do not make old issues look new.

| Exit code | Meaning |
|---|---|
| `0` | No error-level issues |
| `1` | Error-level issues found |
| `2` | Configuration or usage error |
| `3` | Internal error |

## Limitations

Version 1 will not:

- Delete or modify your code
- Find unreachable branches or unused local variables; TypeScript and ESLint already do this
- Analyze runtime behavior or coverage
- Support Vue, Svelte, Astro, or MDX
- Load third-party plugins, or config files written in TypeScript

Fully dynamic imports cannot be resolved statically. deadgraph reports them as warnings and lowers the confidence of affected issues.

## Roadmap

- [ ] **Phase 0:** Feasibility study and comparison with existing tools
- [ ] **Phase 1:** CLI, config loading, file discovery, and test fixtures
- [ ] **Phase 2:** File graph and import resolution
- [ ] **Phase 3:** Symbol graph and export analysis
- [ ] **Phase 4:** Dependencies and monorepos
- [ ] **Phase 5:** AI agent interface: compact format, token limits, summaries, and baseline
- [ ] **Phase 6:** Framework support, starting with NestJS
- [ ] **Phase 7:** npm packaging for Linux, macOS, and Windows on x64 and arm64
- [ ] **Phase 8:** GitHub annotations, `init`, docs, and benchmarks

The scope may change after the Phase 0 findings.

## Built with

deadgraph will be written in Rust on top of [Oxc](https://oxc.rs), which handles parsing, per-file semantic analysis, and module resolution.

## License

The planned license is MIT. A `LICENSE` file will be added before the first release.
