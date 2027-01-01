# CI and baselines

deadgraph exits with:

| Code | Meaning |
|---|---|
| `0` | No error-level issues. |
| `1` | At least one error-level issue. |
| `2` | Configuration, usage, or no entry point was found. |
| `3` | Internal error. Please report it. |

`--exit-zero` always exits 0, for a report-only job.

## Record a baseline

Existing dead code should not block a new change. Record it once:

```bash
deadgraph baseline
```

This writes `deadgraph-baseline.json` in the project. Commit it. Use `--output`
to choose another file.

Then run CI against it:

```bash
deadgraph --baseline deadgraph-baseline.json
```

Issues listed in the baseline are hidden. Any new issue is reported and can fail
the job. A baseline entry is matched by issue code, file and symbol, not by line,
so unrelated edits do not bring old issues back. Regenerate the baseline after
removing code, so that the list gets shorter.

## GitHub Actions

`--format github` prints one annotation per issue, which shows on the pull request:

```yaml
- run: deadgraph --format github --baseline deadgraph-baseline.json
```

Real output on `fixtures/agent-format`:

```text
::error file=src/jobs-dead.js,line=1,col=1,title=deadgraph::unused-file: no entry point reaches this file
::error file=src/utils/date.ts,line=2,col=8,title=deadgraph::unused-export formatLegacyDate: exported but never used
```

Warnings about a file (for example, a file that cannot be read) are printed as `::notice` lines. Warnings about the config, such as an ignore entry that matches nothing, have no file. They go to stderr as plain `warning:` lines.

## Example job

```yaml
- run: deadgraph --baseline deadgraph-baseline.json --format github
```

The job fails on a new error-level issue only. Use `--min-confidence high` to fail
only on the most certain issues while a team is learning the tool.
