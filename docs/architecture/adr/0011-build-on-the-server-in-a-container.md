# 0011: build on the server in a container

## Status

Superseded by [ADR 0012](0012-build-a-static-binary-off-the-server.md)

## Date

2026-12-23

## Context

[ADR 0006](0006-run-as-a-systemd-service.md) left open how the binary for the aarch64
server is built. The workstations are x86_64 or macOS, so building there needs a cross
compiler and the C library of the server's Debian.

## Decision

`deploy/deploy.sh` uploads a commit and builds it on the server in the `rust:1-bookworm`
container, which has the same C library. The binary then runs directly under systemd.
The script goes back to the previous binary when the new one doesn't run.

The unit has no dependency on the drive that holds the app folder. It tries to start
again every 20 seconds without a limit, so the bridge starts once the drive is mounted.

## Consequences

Nobody has to set up cross compiling, and CI needs no access to the server. The server
needs Docker, and the first build takes several minutes. While the drive is missing,
systemd logs a failed start every 20 seconds.
