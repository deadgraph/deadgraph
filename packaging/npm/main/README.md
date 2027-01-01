# deadgraph

Finds dead code in JavaScript and TypeScript projects: unused files, exports,
dependencies and, with NestJS, unused providers. Output can be plain text, JSON,
GitHub annotations, or a compact format for coding agents.

```bash
npx deadgraph --format agent
```

This package is a launcher. The binary comes from a platform package listed in
`optionalDependencies`. Nothing is downloaded at install time, and the package has no install script.

Set `DEADGRAPH_BINARY` to run a binary you built yourself.

Licence: MIT (to be confirmed by the copyright holder; see the LICENSE file).
