# 0007: write all tests in Rust

## Status

Proposed

## Date

2026-12-23

## Context

The end-to-end tests need a Matter controller that pairs with the bridge and
controls the lights. matter.js has the most complete one, but it would add a
second language, a Node toolchain and a second set of dependencies to a small Rust
project. rs-matter also contains a controller, which its own tests use.

## Decision

Write all tests in Rust. `tests/bridge.rs` runs the compiled bridge between fake
lights and a controller built from rs-matter's `Commissioner` and its generated
clients. The fake network is an `avahi-browse` script on the `PATH` of the bridge.

Rules that have to hold for any order of events are property tests with proptest:
Home and light always end up the same, a light keeps its number, damaged input never
panics. They use a fixed seed and store no failures, so every run checks the same
inputs. A failure that a property finds becomes a normal example test.

## Consequences

One toolchain and one set of quality gates cover everything, and the end-to-end
tests take about two seconds, so mutation testing can use them.

Bridge and controller come from the same library. A mistake in how rs-matter reads
the Matter specification can be on both sides and stay invisible. Only pairing with
a real Apple Home shows it, so that stays a manual check before a release.
