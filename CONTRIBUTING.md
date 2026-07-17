# Contributing

Thank you for helping build the BTCPay LDK Lightning Gateway. The project is
experimental and uses phase review gates; contributions must stay within the
currently approved phase.

## Before starting

1. Read [README.md](README.md), the
   [architecture index](docs/architecture/README.md), and relevant ADRs.
2. Check [the backlog](docs/backlog.md) and existing issues.
3. For a significant behavior, public contract, dependency, or architecture
   change, open an issue before implementation.
4. Never use real funds or credentials in tests, fixtures, logs, or reviews.

Do not add out-of-phase features merely because they are useful. Record them in
the backlog with rationale and prerequisites.

## Development expectations

- Preserve regtest as the default and mainnet-disabled behavior.
- Treat timeouts and unknown payment outcomes conservatively.
- Require idempotency before retrying monetary mutations.
- Keep secrets redacted and authenticated transport fail-closed.
- Add focused tests and documentation for changed behavior.
- Run the formatting, lint, test, documentation, audit, and policy checks defined
  by the workspace and CI before requesting review.
- Avoid unrelated formatting or generated-file changes.

## Commit policy

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>(optional-scope): concise imperative description
```

Common types are `feat`, `fix`, `docs`, `test`, `refactor`, `chore`, `ci`,
`build`, and `perf`. Mark incompatible public changes with `!` and explain them
in the commit footer. Keep commits reviewable and do not mix unrelated changes.

Examples:

```text
docs(security): clarify private reporting process
test(config): reject mainnet without explicit gate
```

## Pull requests

Complete the pull request template, link the motivating issue or phase item,
describe security and compatibility effects, and report commands actually run.
Draft pull requests are welcome for early design feedback. Reviewer approval is
not evidence of production readiness or upstream maintainer endorsement.

By participating, you agree to follow [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

