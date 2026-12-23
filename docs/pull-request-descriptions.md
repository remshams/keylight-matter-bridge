# Pull request descriptions

Write for a reviewer who has not read the conversation or issue history. Apply the `unslop` skill when writing or editing a PR description. Use plain English, concrete behavior, and links that help the reviewer check your claims. Keep the description current as the scope changes.

Use the sections below, with the opening description first. Scale the detail to the change. A documentation fix may need only a sentence per section; a change to what Apple Home sees needs enough detail to assess pairing and rollout. Replace examples with facts about the PR.

## Opening description

Start with a short paragraph explaining the problem, what motivated the change, and the resulting behavior. Name the behavior or failure that prompted the work when relevant. Link the originating issue if there is one, but include enough context to understand the PR without opening it.

For example, explain that a light switched off at the wall made the bridge log an error every poll, and that the change marks the light as not reachable in Apple Home and logs once. Avoid opening with a list of files or a chronology of implementation work.

## Visual summary

Follow the opening description with a visual when it shows the change faster than prose: pseudocode, a call tree, a file tree, a Mermaid diagram, or a `diff` sketch of one of these. Pick the smallest view that makes the key point clear. Skip this section when a sentence says enough, such as for a documentation fix.

Read the [pull request visuals guide](pull-request-visuals.md) for an example of each type and when to use it.

## Architecture impact

Use the module names in the [architecture document](architecture/architecture.md). Include a table with one row for each affected module. Describe changes to its responsibilities, dependencies, contracts, or communication with other modules. Include affected parts of what Apple Home sees, such as device types, clusters or attributes, where relevant.

The following rows illustrate a hypothetical reachability change.

| Module | What changed | Effect on callers or boundaries |
| --- | --- | --- |
| `src/sync/` | Treats a failed poll as an unreachable light. | Sets the bridged device's `reachable` attribute. |
| `src/bridge/` | Exposes `reachable` for each light. | Apple Home shows "No Response" for that light. |

If no module changes, keep the table and use a single row stating that, with the actual scope, such as documentation or tooling. Link any updated architecture documentation or ADRs. Do not claim an ownership or dependency change when the PR only updates behavior inside an existing module.

## Important decisions

Explain choices that a reviewer could reasonably question. State the chosen approach, the constraint it addresses, and the tradeoff. Mention a rejected alternative only when it explains the decision. Link relevant ADRs rather than repeating them. If the PR introduces no such decisions, say so briefly.

## After merge

State the actions needed after merging, who should perform them, and their order when it matters. Include redeploying the binary to the server, restarting the service, configuration changes, re-pairing in Apple Home, or follow-up work that the PR requires.

For a change to what Apple Home sees, say whether existing pairings keep working or the bridge has to be removed from Apple Home and paired again, and whether the pairing storage has to be deleted. State any rollback constraints. If merging requires no further action, write "No post-merge action required."

## Risk

Choose `small`, `medium`, or `high` and explain the rating in terms of what could fail and who would be affected. Diff size alone does not determine risk.

- `small` fits a contained change with limited consequences and a straightforward revert, such as a documentation correction.
- `medium` fits a behavior change that can affect how the lights behave in Apple Home or several modules but has a practical recovery path.
- `high` fits a change that could break existing pairings, lose the pairing storage, or leave the lights unreachable from Apple Home.

Name the main failure case, the validation that reduces the risk, and any remaining uncertainty. Explain recovery steps when reverting the commit alone would not restore the previous behavior.

End the section with the human review decision, for example "Human review: required, because the bridged device type changes." See [Human review label](#human-review-label).

## Evidence

Show concrete before and after evidence that the change works.

Show execution output: the test that failed before the change and passes after it, or the log output before and after, and what Apple Home showed. Pseudocode is fine when the full test is long. Never paste pairing codes from a real installation.

For a change with no observable behavior, such as documentation or a refactor, say so and point to the validation below.

## Validation and CI

List the CI jobs executed for the current PR revision and their results: Lint, Test, Coverage and CRAP, Unused dependencies, Mutants (changed code) and `ci-success`. Link the CI runs so reviewers can inspect failures or warnings. Report local checks separately, with the commands and results, so reviewers can tell which checks CI has confirmed. The local checks are listed in the Validation section of `AGENTS.md`.

For each skipped step, name it and explain why it is unnecessary for this PR's scope. For example, mutation checks find no mutants in a documentation-only change because it touches no Rust code. If a required check could not run because of a missing tool, platform, or another blocker, state that limitation and what remains unverified. Say whether new behavior was checked against real lights and Apple Home or only against test doubles. Mark pending checks as pending and update the description when they finish.

## Review focus

Direct the reviewer to the parts that need judgment. Link the relevant files, tests, or ADRs and explain what to verify, such as clamping of light values, feedback loops between polling and Matter updates, or pairing compatibility. Mention test gaps and assumptions that need confirmation.

Keep this specific to the PR. "Check that a polled value is not sent back to the light" gives the reviewer a useful question; "review the code carefully" does not.

## Human review label

When you open a PR, decide whether a maintainer has to review it before it merges. If so, add the `human review required` label, for example with `gh pr create --label "human review required"` or `gh pr edit <n> --add-label "human review required"`. The label is not a section of the description. Record the decision and its reason at the end of the Risk section.

Add the label when any of these apply:

- The risk is `medium` or `high`.
- The PR changes what Apple Home sees: device types, clusters, attributes or the bridge's identity.
- The PR touches pairing, the pairing storage or the commissioning setup.
- The PR changes the requests the bridge sends to the lights, or the deployment.
- The PR changes dependencies, CI, the quality gates or the pre-commit hook.
- The PR adds an architecture decision record or changes module boundaries.
- New behavior rests on light or Apple Home behavior nobody has checked with real devices.

Leave the label off only when none of the triggers above apply, for `small` changes with no behavior change, such as documentation, test-only changes, formatting or refactors that keep what Apple Home sees. If you are unsure, add it.

Decide again when the scope changes, and add or remove the label to match.
