# Expected issues: nest-chain

Written before the matching feature exists, as SPEC section 0 rule 3 requires.
Do not change an expectation just to turn a test green. If one is wrong,
stop and explain why.

## Correction made in Phase 1

The first version (written in Phase 0) said `src/jobs/old-sync.ts` is
`medium`. That was wrong under SPEC sections 8 and 9:

- `src/jobs/loader.ts` is dead, so its dynamic import never runs and cannot
  keep anything alive.
- `medium` needs an unresolvable dynamic import in the same folder, and
  that import must be in a file that runs.

The fixture now has `src/plugins/registry.ts`, which is alive (imported by
`main.ts`) and has an unresolvable `import()`. `src/plugins/legacy.ts` is
dead and sits in the same folder, so it is the `medium` case. `old-sync.ts`
is `high`.

## Expected

| Code | File | Symbol | Confidence | Why |
|---|---|---|---|---|
| unused-file | `src/jobs/loader.ts` | - | high | Nothing imports it. |
| unused-file | `src/jobs/old-sync.ts` | - | high | Nothing imports it. |
| unused-file | `src/plugins/legacy.ts` | - | medium | Dead, and next to an unresolvable dynamic import. |
| unused-export | `src/utils/date.ts` | `formatLegacyDate` | high | No references. |
| nest-unused-provider | `src/mail/legacy-mailer.service.ts` | `LegacyMailerService` | high | Registered in `MailModule.providers`, never injected. |
| nest-unused-provider | `src/mail/template.service.ts` | `TemplateService` | high | Injected only by `LegacyMailerService`, which is dead. Dependency-chain case. |
| nest-unused-module-export | `src/mail/mail.module.ts` | `TemplateService` | high | Exported, and no other module uses it. |

Not expected: `AppService`, `AppModule`, `MailModule`, `formatDate`, `main.ts`,
`registry.ts`, `loadPlugin`. `loader.ts` is a dynamic import with a computed
name, but it is dead, so it does not lower any confidence.

## Known risk

A tool that treats "listed in `providers`" as "used" reports nothing for
`LegacyMailerService` or `TemplateService`. That is the gap the SPEC exists to close.
