# Contributing to Aurora

A useful pull request answers three questions: What changes for the person using Aurora? What happens if the operation fails? How did you check both cases?

## Before you start

Check the existing issues and pull requests for work on the same problem. For a bug, describe the shortest reproduction you know, the expected result, your Aurora revision, and whether you saw it in the GTK shell, SCTK shell, or both. Report security vulnerabilities through the [security reporting process](SECURITY.md), not a public issue.

For a change that crosses processes, first identify who owns the operation. For example, Settings can request a profile change, but it does not own the seat or set a display mode. The [architecture guide](docs/ARCHITECTURE.md) describes these boundaries. Do not work around them by adding privileges, bypassing system authorization, or adding a second async runtime to the compositor.

## Prepare the patch

- Keep the fix, its regression test, and the corresponding user instructions together. Leave unrelated refactors for another PR.
- Use the committed `Cargo.lock`. If the change needs a dependency, explain why existing code is insufficient and what the dependency adds to the build, runtime, and license obligations. Retain third-party notices.
- For UI changes, try the operation without a mouse. Check control names, visible focus, and where focus goes after canceling or closing. Follow the [accessibility guide](docs/ACCESSIBILITY.md).
- For a performance claim, give the workload, hardware, measurement tool, and before/after results under the same conditions. See [performance measurement](docs/PERFORMANCE.md).

## Verify what changed

From the repository root, use the [development checks](docs/DEVELOPMENT.md#verify-a-change) for the component you edited. For documentation, run `python3 scripts/check-doc-links.py` and inspect the rendered page. For user-visible behavior, exercise the actual interface: a valid Terminal desktop entry is not proof that pressing **Enter** opens a usable terminal.

Include the commands, environment, and results in the PR. If a check fails, say where and how. If it requires a physical device or a service you do not have, mark it **NOT RUN** and identify the remaining check. Do not substitute results from an older commit.

## Disclose AI assistance

**If AI wrote or materially changed any code you submit, you must disclose it. You must also understand and be able to maintain it.** This includes tests, scripts, CI, packaging, and executable examples. Rewriting a suggestion by hand does not remove the requirement if its implementation remains in the patch.

Complete the disclosure in the [PR template](.github/pull_request_template.md). Name the tool, identify the affected files, and distinguish what you personally reviewed or tested from what the tool reported. If a generated block is unfamiliar, keep the PR in draft until you can explain it, simplify it, or remove it. The [AI contribution policy](docs/AI_ASSISTED_CONTRIBUTIONS.md) gives an example and the review standard.

## Request review

Use a title that describes the result, such as `shell: restore keyboard focus after closing the launcher`. Explain any migration or recovery step in the description. A human contributor must review the complete diff before requesting merge. A passing workflow, an AI review, or a checked box is not a substitute for that review.
