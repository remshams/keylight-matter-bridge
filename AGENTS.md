# AGENTS.md

keylight-matter-bridge is a Rust Matter bridge that exposes Elgato Key Lights to Apple
Home. It is meant to run in the background as a systemd service on a small
aarch64 Linux server on the home network.

A TypeScript proof of concept with matter.js, which is not published, showed that
the setup works with Apple Home.

## Private data

This repository is public. Never commit data about the operator's home, in code,
tests, docs, commit messages, issues or pull requests:

- host names, user names, paths, IP addresses or network names of real machines
- names, MAC addresses or serial numbers of real lights
- pairing codes, pairing storage or logs of a real installation. With `RUST_LOG=debug`,
  rs-matter also logs the keys that Home trusts.

Use made-up lights in tests and examples, with addresses from `192.0.2.0/24` or
loopback and MAC addresses that start with `02:00:00`. Settings of a real server
belong in a file on that server.

## Architecture documentation

Start with [the architecture document](docs/architecture/architecture.md). Use the
`architecture-docs` skill to change it, and update it in the same change when
modules, dependencies, processes or external systems change. The
[ADR index](docs/architecture/adr/README.md) records decisions and explains when
to add or supersede a record. `architecture.html` is generated from
`architecture.md`; regenerate it in the same change and never edit it by hand.

## General

- Always apply the `unslop` skill when writing or editing any text (responses, code comments, docs, commit messages, etc.)

## Running the bridge

- The settings are environment variables, see `src/config.rs`.
- The bridge logs its pairing code while it is not paired. Pairing is possible for 15
  minutes after a start, so restart the bridge to pair later or to pair it again after
  it was removed from Home.
- On a machine in the same network as real lights, put a stub `avahi-browse` first on the
  `PATH`, as `tests/support/bridge.rs` does. Otherwise the bridge talks to them.

## Domain language

The Key Lights own their state; Matter and Apple Home define how it is exposed.
The bridge translates between the two and owns only its pairing data and the list
of lights it knows.

- Use the project's ubiquitous language and the same word in code, docs, logs
  and conversation:
  - **Light**: one Elgato Key Light on the network, reached through its HTTP API.
  - **Bridge**: this program, a Matter node with one bridged device per light.
  - **Brightness**: the light's brightness in percent. Matter calls it
    **level** (1 to 254); say level only when you mean the Matter value.
  - **Color temperature**: in mireds, the unit both the light (143 to 344) and
    Matter use.
  - **Discovery**: finding lights on the network through mDNS (`_elg._tcp`).
  - **Known light**: a light the bridge has seen before. It keeps its place in Home
    while it is switched off.
  - **Reachable**: the light answers its HTTP API.
  - **Pairing**: commissioning the bridge into Apple Home.
- Organize code by feature, such as discovery, the light API, the Matter bridge
  or syncing state, not by layer. Code that several features share stays in
  shared modules.
- Parse input such as a brightness, a color temperature or a light address once,
  where it enters the program, into a type that only holds valid values. Pass
  that type on instead of the raw number or string.
- Give a closed set of known states its own type, such as on and off, instead of
  booleans or strings.
- The serde models of the light API, which hold only the fields the bridge
  uses, are the model. Don't add entities, aggregates, repositories, domain
  events or a mapping layer beyond the translation between a light and its
  Matter device, and don't add a layer, interface or folder just to match a
  pattern; keeping the project small wins.

## Development

Keep the project small and simple. Handle realistic failure modes only, such as
a light that is switched off at the wall or a slow network; avoid speculative
edge-case and race-condition hardening. See the Trust model section for local
input.

Enable the pre-commit hook once per clone with `git config core.hooksPath .githooks`.
It runs `cargo fmt --check`.

## Validation

- After completing a task or feature, run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo machete`, the changed-code mutation check `git diff --src-prefix=a/ --dst-prefix=b/ <base>... > mutants.diff && cargo mutants --in-diff mutants.diff` (`<base>` is the branch the PR targets, usually `origin/main`; the prefix flags keep the `a/` and `b/` paths that `cargo mutants` expects when git's `diff.mnemonicPrefix` or `diff.noprefix` is set, which otherwise makes it test no mutants), `cargo llvm-cov --lcov --output-path lcov.info`, and `cargo crap --lcov lcov.info` before handoff. A full `cargo mutants` run is optional locally; CI runs it on `main`.
- Use cargo-mutants 27.1.0. Install it with `cargo install --locked cargo-mutants --version 27.1.0` if it is unavailable.
- Use cargo-machete 0.9.2. Install it with `cargo install --locked cargo-machete --version 0.9.2` if it is unavailable.
- Use cargo-llvm-cov 0.9.0 and cargo-crap 0.9.0. Install them with `rustup component add llvm-tools-preview`, `cargo +stable install --locked --version 0.9.0 cargo-llvm-cov`, and `cargo +stable install --locked --version 0.9.0 cargo-crap` if they are unavailable.
- Treat formatting differences, clippy findings, unused dependencies, missed and timed-out mutants, and CRAP scores above the configured threshold as failures. Report any that cannot be resolved.

## End-to-end tests

- Write E2E tests as black-box tests. Drive the application only through its public interface (CLI, HTTP API, or UI) and assert only on externally observable results such as output, exit codes, responses, persisted files, or rendered UI.
- Do not import internal modules, call internal functions, mock internal components, or inspect internal state from E2E tests. Set up preconditions through the public interface where possible. Test harness code that starts real external dependencies (servers, databases, proxies) is fine.

- `tests/support` holds the fake lights, the fake network and the Matter controller
  that stands in for Apple Home. Wait for a result with `until`, never with a fixed
  sleep. Keep the tests fast: mutation testing runs them for every mutant.

## Property tests

- Use a proptest property for a rule that holds for all inputs or any order of
  events, and an example test for a single case.
- Every run uses the same inputs, see `.cargo/config.toml`. When a property fails, add
  the failing input as an example test and fix the code. Don't commit regression files.
- Remove example tests that a property covers completely.
- Keep properties free of files and sockets, so they stay fast.

## GitHub issues

Follow the [GitHub issue guide](docs/github-issues.md) when creating or updating an
issue. Apply the `unslop` skill to the title and body before publishing.

## Pull request descriptions

Follow the [pull request description guide](docs/pull-request-descriptions.md)
when creating or updating a PR description. Apply the `unslop` skill before
publishing it. When you open a PR, decide whether it needs the `human review required`
label, as the guide describes, and set it.

Merge a PR with the label only after the maintainer approves it, through a GitHub review
or a message. Merge a PR without the label once CI passes and its CodeRabbit review is
handled. Leave the label on after approval.

## CodeRabbit

- CodeRabbit does not review pull requests automatically. Each PR gets one CodeRabbit review.
- Request it only when the PR is finished: your own review rounds are done, CI passes, and the branch is rebased onto its base. For a stack, wait until every layer is finished, then request one review per layer. Use `gh pr comment <n> --body "@coderabbitai review"`.
- Fix all actionable findings in one push and add a regression test for every fix that changes behavior. Reply on each thread with the commit that fixes it, or the reason for declining.
- Before replying, review the fix commits against the commit CodeRabbit reviewed, and check that each "Fixed in <sha>" reply points to a commit that addresses that finding.
- Do not request another review, except when a fix changes production behavior for a Major or Critical finding. Then request one incremental review with `@coderabbitai review`.
- If CodeRabbit replies that the rate limit is exceeded, wait the stated time, then trigger the request again. Count from when its message was posted; the number in it does not count down.

## Trust model

keylight-matter-bridge runs on a trusted home network and assumes good operator behavior:

- The configuration (environment variables and the service unit) is set up properly.
- Lights found through discovery, or listed in the configuration, are the
  operator's own Key Lights.

Do not add in-depth validation or defensive checks for local input: no size
caps, symlink or FIFO hardening, permission probes or address allowlists.
Validate only what the code needs in order to function, for example that a
configured light address parses as an IP address.

Responses from the lights are still parsed into valid values: clamp brightness
and color temperature to their ranges instead of passing them on unchecked.
Apple Home's Matter traffic is authenticated by the Matter stack.

Failures must still speak: log a short line that names the light or setting
involved, keep serving the other lights when one is unreachable, and exit
non-zero when the bridge cannot start.

## Commits

- Use Conventional Commits: `<type>(<scope>): <description>`, e.g. `feat(Discovery): ...`.
  Valid types: `feat`, `fix`, `refactor`, `chore`, `build`, `docs`, `perf`, `test`,
  `style`, `ci`, `revert`.
- Include the affected component or module name as the scope, in PascalCase.
- For e2e changes, prefix the component/module scope with `e2e-`, e.g.
  `test(e2e-Bridge): ...`.
- Unless instructed otherwise, commit changes in meaningful implementation chunks.
- Never mix files from different components or modules in one commit. Each commit
  must have a single component/module scope. Split changes across modules into
  separate commits. Repository moves and codebase formatting may each use one commit.
