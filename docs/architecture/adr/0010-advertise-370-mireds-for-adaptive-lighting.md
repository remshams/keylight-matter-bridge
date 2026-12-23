# 0010: advertise 370 mireds for Adaptive Lighting

## Status

Accepted

## Date

2026-12-23

## Context

Since iOS 26, Apple Home offers Adaptive Lighting for Matter lights, according to
Apple's accessory documentation only if the light covers at least 200 to 370 mireds.
Key Lights cover 143 to 344 mireds.

## Decision

Tell Home that a light covers 143 to 370 mireds. The light gets at most 344. Home keeps
showing the value it asked for, because the bridge compares both sides in values the
light can show: 360 in Home and 344 at the light are the same. That also holds after a
restart.

## Consequences

Apple Home can offer Adaptive Lighting. Between 345 and 370 mireds, 2900 K to 2700 K,
the light stays slightly cooler than Home says. Apple doesn't document whether
uncertified bridges get Adaptive Lighting, so this has to be checked with a real
Home.
