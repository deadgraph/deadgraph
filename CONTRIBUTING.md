# Contributing

Thank you for looking at deadgraph. It is pre-alpha, so the design may still change.

## Build and test

```bash
cargo build --release -p deadgraph
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

The toolchain is pinned in `rust-toolchain.toml` (Rust 1.100.1). The Oxc crates are
pinned exactly (`=0.165.1`), and `oxc_resolver` is pinned to `=11.25.1`. Do not loosen
these pins without a note in `DECISIONS.md`.

Benchmarks and the schema check live in `bench/`. See [bench/README.md](bench/README.md).

## Rules for the code

- Only the parser adapter (`crates/deadgraph-core/src/adapter/parse.rs`) and the
  resolver adapter (`crates/deadgraph-core/src/adapter/resolve.rs`) may use Oxc
  types. Nothing outside them may hold an Oxc AST or a lifetime from it.
- The library (`deadgraph-core`) never prints and never exits. Only the CLI does.
- No `unsafe`.
- No hand-written JavaScript or TypeScript parser.
- Output must be deterministic: the same input gives the same bytes, whatever the
  number of threads.

## Fixtures

A fixture is a small project in `fixtures/<name>/`, with an `expected.json`. The
harness (`crates/deadgraph-core/tests/fixtures.rs`) compares the result exactly, in
both directions: a missing issue and an extra issue both fail.

Write the expected result first. Do not change an expectation only to make a test
pass. If an expectation looks wrong, explain why in a comment or in `DECISIONS.md`
before changing it.

## Commits

One logical change per commit. Run the checks above before you push. Do not put
the name of an AI model in a commit message, a pull request, a code comment, or a
file.

## Decisions

When the specification is unclear, choose the option that reports fewer false
issues, and record the choice in `DECISIONS.md`. Missing a real issue is better than
reporting a false one.

## Licence

The licence is MIT, and it has not been confirmed by the owner. Do not add a file
header that names a different licence.
