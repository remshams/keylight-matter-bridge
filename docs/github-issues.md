# GitHub issues

Follow this guide when creating or updating a GitHub issue for keylight-matter-bridge. Apply the `unslop` skill to the title and body before publishing.

## Opening summary

Start every issue body with a short paragraph summarizing the problem or requested feature. State what goes wrong or what the user should be able to do. Keep the title short and specific too.

For example, "A brightness change made in the Elgato app takes more than a minute to show in Apple Home. Report it within a few seconds so both apps agree."

Add supporting details after the summary as needed. For a bug, include the reproduction steps, the light model, actual behavior, expected behavior and the relevant log lines. For a feature, describe the intended behavior and how to verify it. Distinguish confirmed facts from assumptions, especially about how Apple Home or the lights behave.

## Labels

Assign at least one relevant GitHub label to every issue. Check the repository's existing labels and select those that match the work, such as `bug`, `enhancement` or `documentation`. Apply labels through GitHub's issue metadata; mentioning them in the body does not assign them.

## Affected modules

Include an "Affected modules" section. Use the module names in the [architecture document](architecture/architecture.md) and list each affected module when you can identify it. Briefly explain its connection to the issue. Include the affected part of what Apple Home sees, such as a device type, cluster or attribute, where relevant.

For example, a slow update from the Elgato app might list the module that polls the lights and the module that writes Matter attributes. Check the code before treating either as a confirmed cause.

If the impact is uncertain, say "Unknown" and describe what needs investigation. If no module is affected, say "None" and state the scope, such as documentation. Do not invent an architectural impact to fill the section.

## Before publishing

- Confirm that the body starts with a concise problem or feature summary.
- Assign at least one relevant repository label.
- List affected modules, or explain why they are unknown or none apply.
- Leave credentials, tokens and private issue content out of the body.
- Apply the `unslop` skill to the title and body, removing filler and keeping concrete details.
