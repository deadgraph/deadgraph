# Changelog

All notable changes to deadgraph are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Fixed

- An import ending in `.ts` that resolves only to `.d.ts` is resolved, as TypeScript does.
- `.js`, `.cjs` and `.mjs` imports fall back to their `.d.ts` files when no runtime file exists.
- A file named by `main`, `module`, `types` or `exports` is an entry, even when a source file mirrors it.
- A script path with no extension, such as `node dist/main`, is an entry when the file exists.
- A class that extends `PassportStrategy(...)` is live without an injection.
- Exports of an entry, and anything it re-exports, are counted as used.
- An interface and a namespace with one name are reported once.

### Added

- Determinism test across thread counts and formats, and a `deny` CI job (`deny.toml`: licenses, advisories, bans, sources).
- `bench/real-projects.js` and `bench/results/real-projects*`: a check on eight pinned npm packages (six general, two NestJS starters), with a manual review.

- `deadgraph-core` library: config, discovery, parallel parse, resolve, file
  graph, two-pass mark-and-sweep, symbol usage, dependency checks.
- Agent output (`--format agent`): grouped, line-ranged, token-bounded, paged
  with `--after`; `--summary`; escaping of names.
- `deadgraph why <file>` and `why <file:export>`; `explain <code>`; `baseline`.
- NestJS analysis from `@nestjs/core`: provider liveness, module export checks,
  `nest-cli.json` entries.
- `deadgraph init` (`--force`, `--agent`) and `schemas/deadgraph.schema.json`.
- GitHub Actions annotations (`--format github`).
- npm packaging, Linux x64 only: launcher, platform package, build script,
  install test. Not published.
- Benchmarks in `bench/`: token cost and speed against Knip, reproducible.
- TypeORM-style loaders: fixed globs in `DataSource` and `TypeOrmModule.forRoot` make files entries; unused ORM convention files are low confidence.
- Config: an unknown issue code in `rules` (or in a workspace override) is a configuration error, exit 2.
- Robustness tests: truncated, garbage and random inputs must not crash or hang.
- Schema check (`bench/check-schema.js`): `init` output validates against the schema.
- Documentation pages: configuration, issue codes, CI and baselines, agents, known limits, contributing.
- Warnings for ignore entries that match nothing.
- `--workspace <name or folder>` limits the report to one package; `--timings`
  prints the time of each analysis step to stderr.
- Fixture harness with fixtures for resolution, symbols, dependencies, agent
  format, NestJS and monorepos.
- CI workflow: fmt, clippy with `-D warnings`, tests on Linux, macOS and
  Windows (macOS and Windows not yet seen).
- MIT licence text (copyright holder to be confirmed by the owner).

### Not yet

- Windows and macOS runs; platforms other than Linux x64.
- Publishing to npm (package name and scope are owner items).
- Task-level benchmark (SPEC section 11): not run.
- TypeORM loaders in a `forRootAsync` factory that builds its object indirectly, and computed globs. Prisma and Drizzle are convention-only.
