# Real npm packages (high confidence)

Each package is published with its source. The check is mechanical: a high-confidence issue counts as a candidate when its symbol, or the base name of its file, appears in another file of the same package. `unlisted-dependency` is excluded from the check, because it depends on which `package.json` is analysed.

| package | source files | high issues by code | high checked | candidates |
|---|---|---|---|---|
| zod@4.6.7 | 828 | unused-file 18, unlisted-dependency 210, unnecessary-export 6, test-only 1 | 25 | 24 |
| date-fns@4.4.0 | 5120 | unused-file 209, unlisted-dependency 1, unnecessary-export 1 | 210 | 109 |
