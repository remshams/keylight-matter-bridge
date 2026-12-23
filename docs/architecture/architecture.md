# keylight-matter-bridge architecture

keylight-matter-bridge is a Matter bridge that will expose Elgato Key Lights to Apple
Home, built in Rust on rs-matter ([ADR 0002](adr/0002-build-the-bridge-in-rust-with-rs-matter.md))
and run as a systemd service ([ADR 0006](adr/0006-run-as-a-systemd-service.md)).
The project is a scaffold: the binary only prints its name and version. Code is
organized by feature with a small DDD subset
([ADR 0005](adr/0005-organize-code-by-feature.md)).

## Domain language

- **Light**: one Elgato Key Light on the network, reached through its HTTP API.
- **Bridge**: this program, a Matter node with one bridged device per light.
- **Brightness**: the light's brightness in percent. Matter calls it **level**
  (1 to 254).
- **Color temperature**: in mireds, the unit both the light (143 to 344) and
  Matter use.
- **Discovery**: finding lights on the network through mDNS (`_elg._tcp`).
- **Pairing**: commissioning the bridge into Apple Home.

## Context

```mermaid
---
title: keylight-matter-bridge and its surroundings
---
flowchart TD
    user(["Home user<br>Apple Home app"]):::person
    hub["Apple home hub<br>Matter controller"]:::external
    bridge["keylight-matter-bridge<br>Exposes Key Lights to Apple Home"]:::system
    lights["Elgato Key Lights<br>HTTP API, port 9123"]:::external
    storage[("Pairing storage<br>local files")]:::store
    user -->|controls lights| hub
    hub -->|Matter over IPv6, finds the bridge via mDNS| bridge
    bridge -->|finds lights via mDNS, reads and sets their state over HTTP| lights
    bridge -->|keeps pairing data| storage
```

The diagram shows the surroundings the bridge is built for. None of these
connections exist in the code yet.

## Modules and dependencies

Arrows show permitted dependencies. There is one module so far.

```mermaid
---
title: Modules of the keylight-matter-bridge binary
---
flowchart TD
    main["main<br>src/main.rs<br>Entry point, prints name and version"]:::module
```

Features join as module folders next to `main`, following
[ADR 0005](adr/0005-organize-code-by-feature.md): features depend on shared
modules, never on each other, and only `main` wires them together. Rust module
privacy hides each feature's files; reviews check that features don't import
each other.

## Runtime flow

```mermaid
---
title: Starting the scaffold binary
---
sequenceDiagram
    actor Operator
    participant Main as main
    Operator->>Main: run keylight-matter-bridge
    Main-->>Operator: name and version, exit 0
```

## Tests and quality gates

`tests/cli.rs` runs the compiled binary as a black box. Unit tests will sit next
to the code they test. Every change passes rustfmt, Clippy, the tests,
cargo-machete, coverage with a CRAP threshold and mutation testing on the
changed code ([ADR 0004](adr/0004-quality-gates.md)); CI runs the same gates.

## Decisions

The [ADR index](adr/README.md) lists the decisions behind this design.
