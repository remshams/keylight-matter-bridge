# Architecture decision records

This directory holds keylight-matter-bridge's architecture decisions. Each record is one
Markdown file named `NNNN-kebab-title.md`, numbered in decision order. Use the
[template](template.md), with five sections: Status, Date, Context, Decision and
Consequences. No front matter is needed.

## When to write a record

Record decisions that change module responsibilities or dependencies, how the
bridge appears in Apple Home (device types, clusters, pairing), the requests it
sends to the lights, how it is deployed and run, or the quality gates
contributors must follow. Explain the constraint, the choice and the tradeoff.
Test names, routine dependency bumps and implementation details within an
existing module belong in commits and code review.

## Rules

- A record starts as Proposed. Once approved, its status becomes Accepted.
- Accepted records are immutable. Fixing a typo is fine; changing the decision
  requires a new record.
- If a whole decision changes, keep the old content and update only its Status
  to `Superseded by ADR NNNN`, linking the replacement.
- If only part changes, use `Partially superseded by ADR NNNN; all other decisions
  remain accepted.` The replacement must name the clauses it supersedes and link
  the old record.
- Add each record to the index and keep its status current.

## Index

| Record | Title | Status |
| --- | --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-build-the-bridge-in-rust-with-rs-matter.md) | Build the bridge in Rust with rs-matter | Accepted |
| [0003](0003-keep-the-tool-small-and-trust-local-input.md) | Keep the tool small and trust local input | Accepted |
| [0004](0004-quality-gates.md) | Gate changes with Rust tooling, mutants and CRAP | Accepted |
| [0005](0005-organize-code-by-feature.md) | Organize code by feature with a small DDD subset | Accepted |
| [0006](0006-run-as-a-systemd-service.md) | Run as a systemd service | Accepted |
| [0007](0007-write-all-tests-in-rust.md) | Write all tests in Rust | Accepted |
| [0008](0008-the-light-owns-its-state.md) | The light owns its state | Accepted |
| [0009](0009-remember-lights-and-restart-for-new-ones.md) | Remember lights and restart for new ones | Accepted |
| [0010](0010-advertise-370-mireds-for-adaptive-lighting.md) | Advertise 370 mireds for Adaptive Lighting | Accepted |
| [0011](0011-build-on-the-server-in-a-container.md) | Build on the server in a container | Superseded by ADR 0012 |
| [0012](0012-build-a-static-binary-off-the-server.md) | Build a static binary off the server | Accepted |
