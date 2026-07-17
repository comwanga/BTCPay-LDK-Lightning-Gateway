# Security policy

## Project status

This project is experimental, intended for regtest development, and is not ready
for production or real funds. Signet is experimental, mainnet is disabled by
default, LDK Server compatibility can change, and no independent security audit
has been completed.

## Reporting a vulnerability

Please use GitHub's private **Report a vulnerability** security-advisory flow for
this repository. Do not open a public issue, discussion, or pull request with
exploit details. If private reporting is unavailable, contact a repository
maintainer through their published GitHub profile and ask for a private channel
without disclosing the vulnerability.

Include, when possible:

- the affected revision and configuration;
- whether the issue reproduces on regtest or signet;
- impact and prerequisites;
- minimal reproduction steps or a proof of concept;
- any suspected credential, payment, or data exposure;
- a safe remediation suggestion.

Do not test against systems you do not own or have permission to assess. Do not
use mainnet funds to demonstrate a report. Never include private keys, seeds,
macaroons, HMAC secrets, or other live credentials.

Maintainers should acknowledge a report as soon as practical, coordinate a fix
and disclosure timeline with the reporter, and avoid promising a release date
before impact and compatibility are understood.

## Supported versions

There are no supported production releases yet. Security fixes apply to the
active development branch unless a future release policy says otherwise.

