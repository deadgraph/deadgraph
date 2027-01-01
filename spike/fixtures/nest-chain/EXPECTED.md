# Expected issues: nest-chain

Written before any deadgraph feature exists, as the SPEC requires. Do not edit
these to match tool output. If the expectation is wrong, stop and explain why.

| Code | File | Symbol | Confidence | Why |
|---|---|---|---|---|
| `unused-file` | `src/jobs/loader.ts` | - | high | Nothing imports it. |
| `unused-file` | `src/jobs/old-sync.ts` | - | medium | Nothing imports it. It sits next to `loader.ts`, which has a dynamic import with a computed name. |
| `unused-export` | `src/utils/date.ts` | `formatLegacyDate` | high | No references. |
| `nest-unused-provider` | `src/mail/legacy-mailer.service.ts` | `LegacyMailerService` | high | Registered in `MailModule.providers`, never injected. |
| `nest-unused-provider` | `src/mail/template.service.ts` | `TemplateService` | high | Injected only by `LegacyMailerService`, which is dead. This is the dependency-chain case. |
| `nest-unused-module-export` | `src/mail/mail.module.ts` | `TemplateService` | high | `MailModule` exports it, and no module that imports `MailModule` uses it. |

Not expected: `AppService`, `AppModule`, `MailModule`, `formatDate`, `main.ts`.
`loader.ts` has a dynamic import with a computed name. It is not reported as
unresolved, and its confidence is lowered.

Known false-positive risk: a tool that treats `providers` membership as use
will report nothing for `LegacyMailerService` or `TemplateService`. This is
the gap the SPEC is built to close.
