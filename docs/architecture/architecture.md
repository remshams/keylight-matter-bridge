# keylight-matter-bridge architecture

keylight-matter-bridge is a Matter bridge that exposes Elgato Key Lights to Apple
Home, built in Rust on rs-matter ([ADR 0002](adr/0002-build-the-bridge-in-rust-with-rs-matter.md))
and run as a systemd service ([ADR 0006](adr/0006-run-as-a-systemd-service.md)).
[deployment.md](../deployment.md) explains how it gets onto the server.
Code is organized by feature with a small DDD subset
([ADR 0005](adr/0005-organize-code-by-feature.md)).

## Domain language

- **Light**: one Elgato Key Light on the network, reached through its HTTP API.
- **Bridge**: this program, a Matter node with one bridged device per light.
- **Brightness**: the light's brightness in percent. Matter calls it **level**
  (1 to 254).
- **Color temperature**: in mireds, the unit both the light (143 to 344) and
  Matter use.
- **Discovery**: finding lights on the network through mDNS (`_elg._tcp`).
- **Known light**: a light the bridge has seen before. It keeps its place in Home
  while it is switched off.
- **Reachable**: the light answers its HTTP API.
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
    avahi["Avahi daemon<br>mDNS on the server"]:::external
    storage[("Storage folder<br>pairing data, known lights")]:::store
    user -->|controls lights| hub
    hub -->|Matter over IPv6, finds the bridge via mDNS| bridge
    bridge -->|reads and sets their state over HTTP| lights
    bridge -->|asks for lights with avahi-browse| avahi
    lights -->|announce themselves via mDNS| avahi
    bridge -->|keeps pairing data and known lights| storage
```

The light owns its state ([ADR 0008](adr/0008-the-light-owns-its-state.md)). The bridge
owns the pairing data and the list of known lights
([ADR 0009](adr/0009-remember-lights-and-restart-for-new-ones.md)).

## Processes

```mermaid
---
title: One process, one thread for Matter and one per light
---
flowchart TD
    subgraph bridge ["keylight-matter-bridge process"]
        matter["Main thread<br>serves Matter"]:::process
        worker["One thread per light<br>talks HTTP to it"]:::process
        scanner["Discovery thread<br>scans every 30 s"]:::process
        matter -->|passes changes on, gets news from the light| worker
        scanner -->|new address of a light| worker
        scanner -->|new light: start again| matter
    end
```

Home's requests never wait for a light. When a new light turns up, the process
replaces itself, because rs-matter fixes its list of devices at the start.

## Modules and dependencies

Arrows show permitted dependencies.

```mermaid
---
title: Modules of the keylight-matter-bridge binary
---
flowchart TD
    main["main<br>src/main.rs<br>Starts and connects the features"]:::module
    config["config<br>src/config.rs<br>Settings from the environment"]:::module
    bridge["bridge<br>src/bridge<br>Matter devices, pairing"]:::module
    discovery["discovery<br>src/discovery<br>Finds and remembers lights"]:::module
    api["light_api<br>src/light_api<br>HTTP API of a light"]:::module
    sync["sync<br>src/sync<br>Keeps Home and light the same"]:::module
    light["light<br>src/light<br>Shared language: state, id"]:::module
    main --> config
    main --> bridge
    main --> discovery
    main --> api
    main --> sync
    main --> light
    bridge --> sync
    bridge --> light
    discovery --> light
    api --> light
    sync --> light
```

`light` and `sync` are shared modules. `bridge`, `discovery` and `light_api` are
features: they never import each other, and only `main` connects them, following
[ADR 0005](adr/0005-organize-code-by-feature.md). `sync` doesn't know the HTTP API.
It defines the `Connection` trait, and `main` implements it for the HTTP client. Rust
module privacy hides each feature's files; reviews check that features don't import
each other.

## Runtime flow

```mermaid
---
title: A change made in Home and a change made at the light
---
sequenceDiagram
    participant Home as Apple Home
    participant Bridge as bridge
    participant Sync as sync
    participant Light as Key Light
    Home->>Bridge: switch off (Matter)
    Bridge->>Sync: power off
    Note over Sync: waits 20 ms for more changes
    Sync->>Light: PUT /elgato/lights
    alt the light doesn't answer twice in a row
        Sync-->>Bridge: unreachable, change dropped
        Bridge-->>Home: light is unreachable (Matter report)
    end
    loop every 3 s
        Sync->>Light: GET /elgato/lights
        Light-->>Sync: state
        opt the state differs from what Home shows
            Sync-->>Bridge: what changed
            Bridge-->>Home: new state (Matter report)
        end
    end
```

Levels are translated to percent in `bridge`. Home may ask for up to 370 mireds, the
light gets at most 344
([ADR 0010](adr/0010-advertise-370-mireds-for-adaptive-lighting.md)).

## Tests and quality gates

Unit and property tests sit next to the code they test. `tests/bridge.rs` runs the
compiled bridge between fake lights and a Matter controller, all in Rust
([ADR 0007](adr/0007-write-all-tests-in-rust.md)). Every change passes rustfmt, Clippy,
the tests, cargo-machete, coverage with a CRAP threshold and mutation testing on the
changed code ([ADR 0004](adr/0004-quality-gates.md)); CI runs the same gates. Clippy also rejects
fixed waits without a reason (`clippy.toml`), and `tests/file_size.rs` limits the length
of source files.

## Decisions

The [ADR index](adr/README.md) lists the decisions behind this design.
