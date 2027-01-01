# For AI agents

deadgraph is built to be read by an agent with a small context window. Three
habits keep the cost low:

1. Start with the summary, which is small.
2. Read the agent report one page at a time.
3. Before deleting a file, check why it is dead.

## 1. Summary

```text
$ deadgraph --summary fixtures/agent-format
deadgraph/1 summary issues=5 hidden_low=0
unused-file high 3 src=1,src/models=1,src/utils=1
unused-export high 2 src/utils=2
```

The summary is capped at about 200 tokens (`--max-tokens` changes the cap).

## 2. Agent report

```text
$ deadgraph --format agent fixtures/agent-format
deadgraph/1 issues=5 shown=5 hidden_low=0
unused-file high
 src/jobs-dead.js
 src/models/old.ts
 src/utils/format.ts
unused-export high
 src/utils/date.ts 2 formatLegacyDate ; 3 formatOther
```

How to read it:

- The header gives the counts: issues, shown, and how many `low` issues are hidden.
- Each group header is the code, the confidence, and a tag when there is one,
  such as `unused-dependency medium no-node-modules`. The header is written once.
- A file line is `path`, then optionally `line symbol`. A range such as `21-34`
  is used when the item spans several lines.
- ` < other` means the item is dead because `other` is dead. For example,
  `padLabel < formatLegacyDate` means `padLabel` is used only by
  `formatLegacyDate`, which is dead too.
- `warnings=N` counts config and analysis warnings. They are printed to stderr.

File and symbol names are escaped. A newline or control character in a name is
written as an escape, so a file name cannot add a line to the report.

## Token limits and paging

The report is cut at about 2000 tokens by default. The estimate is the byte count
divided by 2, rounded up. That estimate is conservative: on the measured inputs it
is above the real count (see `bench/results/tokens.md`), so the real cost is lower.

When the report is cut, its last line says where to resume:

```text
$ deadgraph --format agent --max-tokens 25 fixtures/agent-format
deadgraph/1 issues=5 shown=1 hidden_low=0
unused-file high
 src/jobs-dead.js
more=4 next: --after 0.00.-.src/jobs-dead.js.00000001.

$ deadgraph --format agent --max-tokens 25 --after 0.00.-.src/jobs-dead.js.00000001. fixtures/agent-format
deadgraph/1 issues=5 shown=1 hidden_low=0
unused-file high
 src/models/old.ts
more=3 next: --after 0.00.-.src/models/old.ts.00000001.
```

The pages join back into the full report. Use `--max-tokens 0` for no limit.

## 3. Narrow the report

Filters combine, so an agent can look only at the files its change touched:

```bash
deadgraph --format agent --file 'src/billing/**' --code unused-export,unused-file
deadgraph --format agent --baseline deadgraph-baseline.json --production
```

## 4. Check a target before deleting

```text
$ deadgraph why src/exp/leaf.ts:leafB src/exp/leaf.ts:leafA
src/exp/leaf.ts:leafA  used
  entry src/index.ts
  -> src/exp/barrel.ts
  -> src/exp/leaf.ts
src/exp/leaf.ts:leafB  unused
  entry src/index.ts
  -> src/exp/barrel.ts
  -> src/exp/leaf.ts
```

`why` takes several targets, one line each, and uses the same token limit.
`why` shows the import chain from an entry to a file. For an export, it shows
whether the export is used.

## 5. Delete and rerun

Report all dead code in one run: a chain such as `A -> B -> C`, where `C` is the
only user of `B`, is reported with its links. After deleting everything reported
and running again, no new issue of the same kind should appear because of the
deletion. `crates/deadgraph-core/tests/rerun.rs` checks this on every fixture.

## Errors

Every error is one line, with an exit code:

```text
$ deadgraph explain not-a-code
deadgraph: unknown code `not-a-code`. Codes: unused-file, unused-export, ... (list shortened)
```

Exit code 2 means a usage or config error. Exit code 3 means an internal error.

## Help and explanations

- `deadgraph --help` is under 600 tokens.
- `deadgraph explain <code>` is under 150 tokens for each code.

## Adding the guidance to AGENTS.md or CLAUDE.md

```bash
deadgraph init --agent
```

This prints a short section, under 150 tokens, to paste into `AGENTS.md` or
`CLAUDE.md`. It writes nothing, and it does not edit those files.
