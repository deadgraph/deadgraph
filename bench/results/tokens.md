# Token cost

Environment: v22.24.0, deadgraph 0.1.0, knip 6.59.0, gpt-tokenizer 4.1.2 (o200k_base).

Supported codes: unused-file, unused-export, unnecessary-export, unused-type-export. "ratio" is deadgraph tokens per item divided by Knip tokens per item. The SPEC threshold is 1.2.

| target | deadgraph issues (supported) | agent tokens (full) | est. tokens | actual/est. | knip items | shared items | deadgraph tokens/item | knip tokens/item | ratio |
|---|---|---|---|---|---|---|---|---|---|
| fixtures/agent-format | 5 (5) | 56 | 95 | 0.589 | 5 | 5 | 11.2 | 11.6 | 0.966 |
| fixtures/symbols | 15 (13) | 191 | 309 | 0.618 | 15 | 13 | 12.92 | 11.33 | 1.14 |
| synthetic-200 (seed 7) | 258 (258) | 2377 | 3035 | 0.783 | 258 | 258 | 9.21 | 9.57 | 0.962 |
| synthetic-2000 (seed 7) | 2505 (2505) | 23565 | 30065 | 0.784 | 2505 | 2505 | 9.41 | 9.9 | 0.951 |
