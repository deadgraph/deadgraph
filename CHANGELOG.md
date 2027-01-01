# Changelog

All notable changes to deadgraph are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- `deadgraph-core` library: config, discovery, parallel parse, resolve, file
  graph, two-pass mark-and-sweep, symbol usage, dependency checks.
- `deadgraph` CLI with text, JSON and GitHub annotation output.
- Fixture harness (`crates/deadgraph-core/tests/fixtures.rs`) with fixtures
  `nest-chain` and `layout`.
- CI workflow: fmt, clippy with `-D warnings`, tests on Linux, macOS and Windows.

### Not yet

- Agent output format, `explain`, baselines, `init`, NestJS analysis, monorepo
  fixtures, npm packaging, benchmarks.
