# AI-assisted contributions

Aurora accepts AI-assisted work. The human submitting it is responsible for the patch, including lines they did not type. The same review and licensing standards apply regardless of how a change was produced.

## What to disclose

Every PR must answer the AI question in the [pull request template](../.github/pull_request_template.md). Select **Yes** if a tool generated or materially modified code, tests, scripts, workflows, packaging, or commands included in the contribution. This covers inline completions as well as patches from chat tools and coding agents. Disclose material AI authorship of technical documentation too. A spelling correction or a discussion that contributes no implementation or technical content does not require a separate account.

Name the tool or service (and model if known), identify the affected files or sections, describe the tool’s part, and state what a human actually reviewed and verified. Do not paste private prompts, credentials, or user data. Never send material to a tool unless you have permission to share it.

**Example disclosure (illustrative, not test evidence):** “I used an AI coding assistant to draft the missing-file test in `crates/aurora-shell-common/src/wallpaper.rs`. I changed the fixture to use a temporary directory, read the decoder’s error path, and ran the test locally. I did not test a graphical session.” In a real PR, identify the actual service and include the exact test command and result.

## What the human reviewer should be able to ask

- What input reaches this code, what state can it change, and which process has permission to do that?
- What happens on invalid input, cancellation, or loss of the service? Who releases any files, processes, or other resources?
- Which API and dependency versions did you check? Which test would catch the original bug, and what does it *not* cover?
- If the tool suggested copied or adapted material, where did it come from, and are its license and attribution compatible with the project?

Read the complete diff against the actual source. Remove unnecessary branches and dependencies. Do not claim an agent’s test run as independent human verification, invent provenance, or attest to a manual check no one performed.

## Merge rule

An agent may prepare a draft. **Do not merge while disclosure or accountable human review is missing.** A reviewer may ask the contributor to explain a specific line, demonstrate a failure case, or split the change. If the contributor cannot explain or safely maintain a generated part, revise it or leave it out. Disclosure is required, but disclosure alone is not approval.
