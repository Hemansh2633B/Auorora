# Documentation quality policy

Documentation is part of the implementation. A change is not complete when the code works only for its author; the required user, operator and maintainer instructions must describe the behavior that actually ships.

## Documentation must follow the change

| When a patch changes… | Update in the same pull request |
|---|---|
| A visible operation, label, shortcut or default | The relevant user guide, example and test procedure. |
| Process ownership, protocol or authority | [Architecture](ARCHITECTURE.md) and the affected security or IPC guide. |
| A test, fixture or qualification boundary | The relevant release record, including what the test can and cannot prove. |
| Packages, dependencies, install paths or service activation | [Fedora installation](FEDORA_INSTALLATION.md), package manifests and installed-payload tests. |
| Availability, failure or recovery behavior | [Implementation status](IMPLEMENTATION_STATUS.md) and [known limitations](KNOWN_LIMITATIONS.md). |
| A keyboard, touchpad or laptop control | The [shortcut reference](KEYBOARD_SHORTCUTS.md), diagnostics and physical worksheet where applicable. |
| An application, desktop entry or icon | [Application catalogue](APPLICATIONS.md), [icon guide](../icons/README.md) and this documentation index. |
| A public interface, configuration key or file format | The relevant reference, compatibility notes, examples and migration guidance. |

Pin test evidence to the full commit SHA. Link the exact workflow run and job for that revision. Preserve failures and **NOT RUN** observations. A hardware claim requires a real device, operator, procedure, expected result and observed result. A test result from a pull request does not automatically qualify its later merge commit or release package.

## Source of truth and status language

Describe each claim at the right evidence level:

- **Implemented** means the code path exists. It does not mean it is reliable or supported on all hardware.
- **Automated test passed** means a named test passed on a named revision and environment.
- **Manually verified** means a person performed and recorded the described procedure.
- **Hardware-qualified** means the result is tied to the named hardware, firmware, kernel, driver and software revision.
- **NOT RUN** means no observation is available. Do not replace it with an inference from a build, mock, screenshot or adjacent test.

When documents disagree, inspect the current source, package manifests, tests and exact workflow evidence. Correct the current user-facing document and mark older pages as historical; do not silently rewrite a historical result to match newer behavior.

## Markdown and accessibility requirements

All Markdown in the repository should render clearly on GitHub and remain usable with keyboard navigation and assistive technology.

1. **Use a meaningful heading structure.** Use one page title, do not skip heading levels, and keep sections in a logical order. Do not use bold text as a substitute for a heading.
2. **Write descriptive links.** Use destination names such as \`Fedora installation guide\`, not "click here", "this" or a raw URL as the only link label. Prefer relative links for files within this repository.
3. **Provide useful image alternatives.** Describe the information conveyed by an image. Use an empty alternative only for a purely decorative image. Do not repeat the surrounding caption verbatim.
4. **Use code fences with a language label.** Mark shell commands as \`bash\`, configuration as its actual format, and source examples as the appropriate language. Include prerequisites, working directory and privilege requirements where they matter.
5. **Keep tables simple.** Give every column a clear header. Avoid tables for long prose, nested lists or step-by-step instructions; use headings and lists instead. Keep tables narrow enough to read on a small screen.
6. **Do not rely on colour or visual position alone.** State status in text, use descriptive link labels and identify the selected item in words as well as styling.
7. **Use exact, reproducible commands.** Do not use ellipses, unexplained placeholders or machine-specific paths in commands presented as copy-ready instructions. Explain any placeholder before the command.
8. **Keep pages focused.** Split long procedures from reference material. Add links to related pages instead of duplicating a second, potentially stale version of the same instructions.
9. **Date and qualify volatile information.** Version-specific instructions, compatibility statements and performance observations must identify the revision or test environment.
10. **Check the rendered result.** Inspect headings, lists, code blocks, image alternatives, links and tables in GitHub's Markdown renderer before merging.

Avoid decorative HTML layouts when ordinary Markdown communicates the same information. Existing branded artwork may remain where its alternative text and surrounding structure are meaningful.

## Release documentation

The release-preparation guide at [RELEASE_1.0.1.md](RELEASE_1.0.1.md) is the authority for the proposed 1.0.1 release. Versioned qualification ledgers remain tied to their original commits. Do not label a draft, a development build or a documentation-only pull request as a stable release.

## Before review

Run the repository documentation checker from the checkout:

\`\`\`bash
python3 scripts/check-doc-links.py
\`\`\`

Then inspect the rendered Markdown and walk through the documented user and operator commands where practical. A link checker cannot establish that a command is safe, a workflow is current, an image has useful alternative text or a real device behaves as described.