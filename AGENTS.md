# AGENTS.md

keylight-matter-bridge is a Rust Matter bridge that shows Elgato Key Lights in Apple Home.

Read [Tests and checks](docs/agents/testing.md) before you write a test or run the checks. The [architecture document](docs/architecture/architecture.md) and the [decision records](docs/architecture/adr/README.md) explain why the code is the way it is.

## Private data

This repository is public. Never commit data about the operator's home, in code, tests, docs, commit messages, issues or pull requests:

- host names, user names, paths, IP addresses or network names of real machines
- names, MAC addresses or serial numbers of real lights
- pairing codes, pairing storage or logs of a real installation. With `RUST_LOG=debug`, rs-matter also logs the keys that Home trusts.

Use made-up lights in tests and examples, with addresses from `192.0.2.0/24` or loopback and MAC addresses that start with `02:00:00`. Settings of a real server belong in a file on that server.

## Design

- Keep the project small. Handle only realistic failures, such as a light without power or a slow network.
- Split code by feature, not by layer. Features never import each other, only the shared modules that the [module diagram](docs/architecture/architecture.md#modules-and-dependencies) allows. `main` connects them.
- Use the [domain terms](docs/architecture/architecture.md#domain-language) in code, docs and logs. Say "level" only for the Matter value, otherwise "brightness".
- Parse input once, where it enters the program, into a type that holds only valid values. Give a closed set of states, such as on and off, its own type.
- Don't add entities, repositories, domain events or a mapping layer beyond the translation between the serde models of the light API and Matter. Don't add an interface just to match a pattern.
- When modules, dependencies, processes or external systems change, update the architecture document in the same change.

## Trust model

Assume that the configuration is correct and the lights belong to the operator. Validate only what the code needs to work. Don't add size caps, symlink hardening, permission probes or address allowlists.

Still clamp the values that lights report to their valid ranges. When something fails, log a short line that names the light or setting, keep serving the other lights, and exit non-zero if the bridge can't start.

## Running the bridge

Outside the tests, the bridge talks to the real lights on this network. To prevent that, put a stub `avahi-browse` first on the `PATH` and use an empty storage folder, as `tests/support/bridge.rs` does. See [deployment](docs/deployment.md) for settings and pairing.

## Commits and merging

- Valid commit types: `feat`, `fix`, `refactor`, `chore`, `build`, `docs`, `perf`, `test`, `style`, `ci`, `revert`. A repository move or formatting run may be one commit.
- A PR that changes pairing, what Apple Home sees, the requests to the lights or the deployment also needs the `human review required` label. Say in it whether existing pairings keep working.
- Merge a PR with that label only after the maintainer approves it, in a review or a message, and leave the label on. Merge others once CI passes.
