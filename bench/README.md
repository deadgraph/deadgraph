# Benchmarks

Two benchmarks can be reproduced here. A third, the task-level benchmark from SPEC section 11, has **not been run**.

## Reproduce

```bash
cargo build --release -p deadgraph --target x86_64-unknown-linux-musl
cd bench && npm ci && cd ..
node bench/run-tokens.js      # writes bench/results/tokens.{json,md}
node bench/run-speed.js       # writes bench/results/speed.{json,md}
```

The synthetic projects come from `gen-project.js <dir> <files> <seed>`. The same arguments give the same files, byte for byte. The scripts write them under `target/bench/`.

Versions are pinned in `package.json` and `package-lock.json`: Knip 6.59.0 and gpt-tokenizer 4.1.2.

## 1. Token cost (`results/tokens.md`)

Counts the tokens of deadgraph's agent output and of Knip's `compact` output, with gpt-tokenizer `o200k_base`. Compares the cost per reported item on the issue kinds both tools report. The SPEC threshold is 1.2.

Limits:
- One tokenizer only. Another model will count differently.
- Fixtures and synthetic projects only. No real repositories.
- The item sets are not identical on the fixtures; `shared items` says how many are the same.
- Knip is run with default settings and no `knip.json`.
- `actual/est.` is the ratio of real tokens to the internal estimate (bytes / 2, rounded up). Below 1 means the estimate is conservative.

## 1b. Accuracy on known answers (`results/truth.md`)

`gen-truth.js` writes a project whose dead files, exports and dependencies are fixed by construction, with the answer in `truth.json`. `score-truth.js` runs deadgraph and Knip on 6 projects (2 sizes × 3 seeds) and counts precision and recall per category.

Run: `node bench/score-truth.js` (needs `target/debug/deadgraph`).

The result is that both tools score 100% on these patterns, so this benchmark does not tell them apart. It does not measure accuracy on real code.

## 2. Speed (`results/speed.md`)

Wall-clock time including process start, median of 5 runs, on synthetic projects of 200, 2,000 and 10,000 files. Run in a container, so the numbers are not from a dedicated machine.

## Schema check

`node bench/check-schema.js [binary]` runs `init` on three projects and validates the output against `schemas/deadgraph.schema.json`. It also checks that the schema rejects several mistakes.

## 3. Task-level benchmark (not run)

SPEC section 11 asks for the token cost per correctly cleaned item, over a whole task: run the tool, read the output, make the change, and check the result. It needs:
- at least five pinned open-source repositories, two of them NestJS;
- an agent and model that do the cleaning, run at least five times per tool;
- a check that build and tests stay green, and that the removed items are on a list checked by hand.

None of that has been run. No results are reported for it.
