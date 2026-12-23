# 0009: remember lights and restart for new ones

## Status

Accepted

## Date

2026-12-23

## Context

Apple Home recognizes a bridged light by its endpoint number and unique id. If those
change, the light loses its room and its automations. Lights get new IP addresses,
are renamed and are switched off at the wall while the bridge starts. The list of
devices in rs-matter is fixed while it runs.

## Decision

Identify a light by its MAC address, which it announces through mDNS. The bridge
keeps every light it has seen in `lights.json` in its storage folder, with its name,
last address and endpoint number. Numbers count up from 2 and are never used again.

It scans the network with `avahi-browse` every 30 seconds:

- A known light with another address is followed at once.
- A known light that doesn't answer stays in Home as unreachable.
- When something else is found at a light's last address, the bridge forgets that
  address. Otherwise Home would control the wrong light.
- A new light is added once it answers like a Key Light. The bridge then replaces its
  process with a new one, which takes about a second.

`avahi-browse` stays an external program, as in the proof of concept, because the
Avahi daemon already runs on the server and owns the mDNS cache.

## Consequences

Lights keep their place in Home. The bridge now owns the known lights in addition to
its pairing data, and losing the storage folder means pairing again. A light that is
gone for good stays in Home as unreachable until its entry is removed from
`lights.json` while the bridge is stopped. Only then can its number go to another
light. A light replaced by a new one is a new
light. The server needs the `avahi-utils` package.
