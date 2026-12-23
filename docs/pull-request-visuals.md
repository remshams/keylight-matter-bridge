# Pull request visuals

Pick the smallest view that makes the key point clear. Most PRs need one visual, some need two, and none needs every type below. Keep only the calls, files, modules, states, and boundaries the reviewer needs to follow the change, and place each visual next to the short text it supports.

The visual types and examples below are adapted from the `show-me` skill by [Dex Horthy](https://github.com/dexhorthy) ([HumanLayer](https://github.com/humanlayer/humanlayer)), via the `pr` skill in [mattpocock/skills](https://github.com/mattpocock/skills).

## Pseudocode

Use for logic or an algorithm.

```text
every poll interval, for each light
  read the light's state
  if it differs from the last known state
    store it as the last known state
    write it to the light's Matter attributes
```

## Call tree

Use for runtime control flow.

```text
main
  discovery::find_lights
  bridge::start
    bridge::add_light (per light)
  sync::run
    light::read_state
    bridge::update_light
```

## File tree

Use for file responsibilities or a broad refactor. Keep it shallow.

```text
src/
├── main.rs         # wires the features together
├── discovery/      # finds lights through mDNS
├── light/          # Key Light HTTP API and its models
├── bridge/         # Matter node and bridged devices
└── sync/           # keeps lights and Matter state in step
```

## Mermaid diagram

Use for interaction between modules or services, control flow, or data flow. GitHub renders `mermaid` code blocks as diagrams.

```mermaid
sequenceDiagram
    participant Hub as Apple home hub
    participant Bridge as keylight-matter-bridge
    participant Light as Key Light
    Hub->>Bridge: set level 127
    Bridge->>Light: PUT brightness 50
    Light-->>Bridge: 200 OK
    Bridge-->>Hub: attribute report
```

## Diff sketch

Use a `diff` block when the point is what changes and the surrounding shape already exists. Give the diff the shape of the topic: a file tree, a call tree, control flow, or an output contract.

A file layout change:

```diff
 src/
 └── light/
     ├── client.rs
+    ├── brightness.rs    # Brightness value object
     └── model.rs
```

A call tree change:

```diff
 sync::run
   light::read_state
+  bridge::set_reachable
   bridge::update_light
```

A control flow change:

```diff
 poll light
   send GET /elgato/lights
-  if the request fails
-    log the error
+  if the request fails
+    mark the light unreachable
+    log once until it answers again
```

A light request change:

```diff
 {
   "numberOfLights": 1,
   "lights": [{
     "on": 1,
     "brightness": 50,
+    "temperature": 213
   }]
 }
```

## Whole code block

Show the whole block when most of it is new, when leaving out context would hide ownership or order, or when the reviewer needs the exact target shape.

```rust
fn brightness_from_level(level: u8) -> Brightness {
    Brightness::clamped(u16::from(level) * 100 / 254)
}
```
