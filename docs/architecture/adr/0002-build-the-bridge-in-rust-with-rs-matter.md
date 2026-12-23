# 0002: build the bridge in Rust with rs-matter

## Status

Accepted

## Date

2026-12-09

## Context

A TypeScript proof of concept with matter.js exposed two Elgato Key Lights to
Apple Home as color temperature lights behind a Matter bridge. It discovered the
lights with `avahi-browse`, sent changes from Home to the light API and polled
the lights so changes from the Elgato app reached Home. It ran on
the home server from a Node runtime copied into the app folder.

The bridge is meant to run unattended on that server. Matter has two other mature
implementations: the official C++ SDK (connectedhomeip), whose build setup and
code generation are heavy for a home tool, and rs-matter, the Rust
implementation under the same project-chip organization. rs-matter 0.5.1
(2026-11-29) ships a bridge example and the On/Off, Level Control and Color
Control clusters the lights need.

## Decision

Build keylight-matter-bridge as a single Rust binary on rs-matter. It exposes each light
as a bridged color temperature light behind one Matter aggregator, with on/off,
brightness and color temperature, like the proof of concept. The proof of concept
stays the reference for behavior.

## Consequences

The bridge becomes a native binary with no runtime to install, and it shares the
toolchain and quality gates of the other Rust projects. rs-matter is still
before 1.0, so upgrades can change its API, and it is less widely used with
Apple Home than matter.js or the C++ SDK. Gaps in its color control or bridge
support would have to be worked around or fixed upstream. The bridge stays an
uncertified accessory: Apple Home asks to "Add Anyway" when pairing, whichever
implementation is used.
