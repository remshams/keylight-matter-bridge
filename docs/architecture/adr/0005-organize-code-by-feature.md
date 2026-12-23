# 0005: organize code by feature with a small DDD subset

## Status

Accepted

## Date

2026-12-09

## Context

The Key Lights own their state and Matter defines how Apple Home sees it. The
bridge translates between the two and owns no data apart from its pairing
storage. Full tactical domain-driven design (entities, aggregates, repositories,
domain events) would add mapping layers and duplicate types with no payoff. The
other small Rust tools keep a subset of DDD for the same reason.

## Decision

Use this subset only:

- **Feature split.** Each feature is one module folder that owns its code, such
  as discovery, the light API, the Matter bridge and syncing state between them.
  Features depend on shared code, never on each other. Only `main` wires
  features together.
- **Ubiquitous language.** The terms in `AGENTS.md` and the architecture document
  are used the same way in code, logs and docs.
- **Value objects for parsed input.** Brightness, color temperature and light
  addresses are parsed once into types that only hold valid values.
- **Types for closed state sets**, such as on and off.

The serde models of the light API, holding only the fields the bridge uses, are
the model. The translation between a light and its Matter device is the only
mapping.

Each feature's `mod.rs` keeps its files private and re-exports only what `main`
uses. That privacy is the only automatic check; reviews check that features
don't import each other.

## Consequences

The code for one feature sits in one folder, and the module diagram shows the
dependency rule directly. Rust offers no cheap way to forbid imports between
sibling modules of one crate, so the rule relies on review. The exact features
are named when they are implemented and added to the architecture document.
