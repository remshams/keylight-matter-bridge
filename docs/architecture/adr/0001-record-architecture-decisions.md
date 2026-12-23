# 0001: record architecture decisions

## Status

Accepted

## Date

2026-12-09

## Context

keylight-matter-bridge starts from a working TypeScript proof of concept and a choice to
rebuild it in Rust. The reasons behind that choice, and the rules the project
follows, should be easy to find before the first feature lands.

## Decision

Record architecture decisions as short Markdown ADRs in
`docs/architecture/adr/`, using Status, Date, Context, Decision and
Consequences. The [README](README.md) indexes every record. Accepted records are
immutable apart from typo fixes and superseding status notes. A changed decision
needs a new record that links the old one; partial replacements name the clauses
they supersede. The [architecture document](../architecture.md) describes the
current structure. Routine implementation choices stay in commit messages and
code review.

## Consequences

Contributors can find why a rule exists and what replaced it. Each significant
decision adds a file and an index entry; ordinary changes need neither.
