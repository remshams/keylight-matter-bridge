# 0006: run as a systemd service

## Status

Accepted

## Date

2026-12-09

## Context

The bridge has to run in the background so Apple Home can reach the lights at any
time. The target is a small aarch64 server with Debian 12, on the same subnet as
the lights and the home hub, with IPv6. Its data drive may only be mounted some
time after a reboot.

## Decision

Run keylight-matter-bridge as a native aarch64 binary under a systemd service:

- The pairing storage lives in the app folder on the server, so pairing survives
  restarts and new versions. The service writes only there.
- The unit runs as an unprivileged user and waits for the drive that holds the
  app folder.
- The bridge uses the host network directly; mDNS and Matter need multicast and
  IPv6 on the LAN.

Settings of the real server, such as its address and paths, stay in a file on
that server and out of this public repository.

How the binary is built for aarch64 (on the server, in a container or by cross
compiling) is decided with the first deployment.

## Consequences

The service needs no Node or container runtime. While the drive is not mounted
the bridge is offline and Apple Home shows the lights as not responding. Running
two copies of the bridge with the same pairing data at the same time confuses
Apple Home.
