# 0008: the light owns its state

## Status

Proposed

## Date

2026-12-23

## Context

A light can change without Home: through its button, the Elgato app or a power cut.
Matter keeps its own copy of the state, and rs-matter sets every light to the copy
from before a restart when it starts. In the proof of concept a failed request left
Home with a wrong state for good, an unreachable light at startup stopped the
bridge, and dimming waited until the slider rested.

## Decision

- The light's own state wins. The bridge reads it every three seconds and corrects
  Home. It doesn't send the light the values that rs-matter sets while it starts.
- A change made in Home goes out after 20 ms, which joins the parts of one command
  into one request. While a request is on its way, newer changes replace each
  other, so a dimmed light follows the slider with the latest value.
- A request carries only what Home changed. While Home fades a color, a light that
  someone switches off by hand stays off.
- A failed change is tried once more. After two failed requests in a row the light
  counts as unreachable and the change is dropped, so a light that comes back hours
  later doesn't jump to an old wish.
- Each light has a thread of its own for its requests. A light that doesn't answer
  never delays Home or another light.

`sync::agreement` makes these decisions without threads, sockets or a clock, and the
property tests run it through random orders of events.

## Consequences

Home and light agree again within one reading after any failure. A change made in
Home while a light is off is lost on purpose. Changes made outside Home take up to
three seconds to show up, and every light gets a small request that often.
