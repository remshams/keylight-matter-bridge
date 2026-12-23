# 0003: keep the tool small and trust local input

## Status

Accepted

## Date

2026-12-09

## Context

keylight-matter-bridge runs on a home network, on a machine the operator controls, and
talks to the operator's own lights. Defensive checks against the operator or
against the lights would make the code much larger than its job and harder to
test.

## Decision

keylight-matter-bridge assumes good operator behavior. The configuration and the service
unit are set up properly, and the lights it finds or is given are the
operator's. Do not add in-depth validation or defensive checks for local input:
no size caps, symlink or FIFO hardening, permission probes or address
allowlists. Validate only what the code needs to work, for example that a
configured light address parses as an IP address.

Values from the lights are parsed into valid values: brightness and color
temperature are clamped to their ranges before they reach Matter.

Failures must still speak. Log a short line that names the light or setting
involved, keep serving the other lights when one is unreachable, and exit
non-zero when the bridge cannot start.

## Consequences

The code stays small. A misconfigured machine produces a clear error, but the
bridge does not protect against configuration that is wrong on purpose.
Proposals for new local-input checks need a realistic failure, not a
hypothetical attacker on the home network. The `AGENTS.md` Trust model section
states the same rule for contributors.
