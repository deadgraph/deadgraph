# Real npm packages (high confidence)

Each package is published with its source. The check is mechanical: a high-confidence issue counts as a candidate when its symbol, or the base name of its file, appears in another file of the same package. `unlisted-dependency` is excluded from the check, because it depends on which `package.json` is analysed.

| package | source files | high issues by code | high checked | candidates |
|---|---|---|---|---|
| zod@4.6.7 | 828 | unused-file 18, unlisted-dependency 210, unnecessary-export 6, test-only 1 | 25 | 24 |
| date-fns@4.4.0 | 5120 | unused-file 209, unlisted-dependency 1, unnecessary-export 1 | 210 | 109 |
| immer@11.2.26 | 24 | unused-file 1, unnecessary-export 6, unused-type-export 3, unused-export 2 | 12 | 5 |
| valibot@1.6.0 | 6 | unused-file 2 | 2 | 0 |
| ts-pattern@5.9.2 | 43 | unused-file 1 | 1 | 0 |
| superjson@2.2.7 | 26 | unused-export 5 | 5 | 5 |
| nest-starter@0.0.1 | 20 | unlisted-dependency 1, nest-unused-module-export 1 | 1 | 1 |
| nestjs-starter-kiit@1.1.0 | 86 | unused-file 26, unlisted-dependency 14 | 26 | 24 |
