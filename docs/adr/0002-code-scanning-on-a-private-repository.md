# 2. Code scanning on a private repository

Date: 2026-12-22. Status: accepted.

## Context

CodeQL validation is required before a review. The repository is private and code
scanning is not enabled: the API answers 403.

## Decision

`codeql.yml` is ready and skipped while the repository is private. Until then
`tools/verify.sh` is the gate: Clippy with warnings denied, a written justification
for every `unsafe` block, tests, and an Android build.

## Consequences

This does not replace CodeQL: no data-flow analysis is performed. It starts by
itself once the owner makes the repository public. With GitHub Advanced Security on
a private repository, the `if` condition of the job has to be removed.
