# Tests and checks

## Before a PR is ready

Run the checks that CI runs. Replace `origin/main` if the PR targets another branch.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
shellcheck deploy/*.sh # when a deploy script changed
test "$(wc -w < AGENTS.md)" -lt 500 # when AGENTS.md changed
cargo test
cargo machete
cargo llvm-cov --lcov --output-path lcov.info
cargo crap --lcov lcov.info
git diff --src-prefix=a/ --dst-prefix=b/ origin/main... > mutants.diff
cargo mutants --in-diff mutants.diff
```

- The last two commands test the mutants in committed changes. Keep the prefix flags: with git's `diff.mnemonicPrefix` or `diff.noprefix` set, `cargo mutants` otherwise finds no mutants and passes.
- Missed and timed-out mutants count as failures. Report every failure you can't resolve.
- CI runs all mutants on `main`, so a full `cargo mutants` run is optional.
- A change that touches no code, tests, scripts or build files needs none of these checks, except the word limit for `AGENTS.md`.
- In a new clone, run `git config core.hooksPath .githooks` once. The hook rejects unformatted code.

## Tools

[ci.yml](../../.github/workflows/ci.yml) pins the versions of cargo-machete, cargo-llvm-cov, cargo-crap and cargo-mutants. Install a missing one with `cargo install --locked <tool>@<version>`, and compare versions when a result differs from CI. cargo-llvm-cov also needs `rustup component add llvm-tools-preview`.

## End-to-end tests

- Drive the compiled bridge or the deploy script only from outside: through Matter, fake lights, a fake network, settings, signals or stub programs. Assert on what Home, a light or the operator can see, such as the log, exit codes and stored files.
- `tests/support` holds the fake lights, the fake network and the Matter controller that stands in for Apple Home.
- Keep the tests fast. Mutation testing runs them for every mutant.

## Property tests

- Write a proptest property for a rule that holds for all inputs or any order of events, and an example test for a single case. Remove example tests that a property covers completely.
- Keep properties free of files and sockets, so they stay fast.
- Every run uses the same inputs, see `.cargo/config.toml`. When a property fails, add the failing input as an example test and fix the code.
