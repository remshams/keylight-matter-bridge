# 0012: build a static binary off the server

## Status

Accepted

## Date

2026-12-24

## Context

[ADR 0011](0011-build-on-the-server-in-a-container.md) had the server build the binary. On
the first deployment the compiler took 5 GB of memory. The server ran out of it, barely
responded for two hours, and another service stopped.

## Decision

`deploy/deploy.sh` builds on the workstation for `aarch64-unknown-linux-musl` and uploads
the finished binary. This target links everything into the binary, so the C library of the
server doesn't matter. No dependency contains C code, so the linker that comes with Rust is
enough to link the bridge on every workstation. CI runs the tests on this target.

These parts of ADR 0011 stay: the script goes back to the previous binary when the new one
doesn't run. The unit has no dependency on the drive that holds the app folder and tries to
start again every 20 seconds without a limit, so the bridge starts once the drive is mounted.

## Consequences

A deployment costs the server almost nothing, and it no longer needs Docker. The workstation
needs the Rust target once. A dependency with C code would need a cross compiler. While the
drive is missing, systemd logs a failed start every 20 seconds.
