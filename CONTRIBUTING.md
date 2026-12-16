# Contributing to Aurora

Thank you for taking the time to improve Aurora. Contributions should be focused, testable and understandable by the person submitting them. This project is an operating-system desktop environment: changes can affect user sessions, input, files, permissions and recovery paths, so correctness matters more than patch size.

## Before opening a change

1. Read the [project overview](README.md) and this guide.
2. Review [Architecture](docs/ARCHITECTURE.md), [Development](docs/DEVELOPMENT.md) and the relevant component documentation.
3. Check open issues, the roadmap and existing architecture decisions before starting duplicate work.
4. For a cross-component or protocol change, document the ownership and failure boundaries before implementation.

## Contribution principles

- Keep each change focused and reviewable.
- Do not claim a feature is complete without tests or a clearly stated validation boundary.
- Prefer established Wayland, freedesktop and Linux interfaces over private protocols where they meet the requirement.
- Do not add dependencies without explaining their purpose, licence, build requirements and runtime cost.
- Do not introduce a second asynchronous runtime into the compositor event loop.
- Do not bypass Linux authorization mechanisms or run desktop components as root.
- Add tests for parsing, state transitions, protocol handling, permission checks and failure paths.
- Update the documentation in the same pull request when behavior, dependencies, configuration, packaging or supported interfaces change.
- Preserve GPL-3.0-only compatibility and retain third-party notices.

## Rust and build conventions

Use the Rust toolchain supported by the repository, the committed \`Cargo.lock\` and the workspace feature profiles used by CI. The workspace currently declares Rust 1.80.1 as its minimum version. Do not update the lockfile or dependency graph incidentally.

Run the relevant formatting, build, lint, test and documentation commands from [Development](docs/DEVELOPMENT.md#verify-a-change). Include the exact commands and results in the pull request. If a check cannot run because a dependency, device or service is unavailable, report it as **NOT RUN**; do not describe it as passing.

## AI-assisted contributions

Aurora permits AI-assisted development, but undisclosed generated code and code that the submitter does not understand are not acceptable. The [AI-assisted contribution policy](docs/AI_ASSISTED_CONTRIBUTIONS.md) is mandatory for all code contributions. Disclose AI-generated or materially AI-modified code in the pull request, identify the affected files and describe the human review and tests performed.

The submitting person remains responsible for every line in the diff. A generated patch must be understood, checked against the actual APIs and project architecture, tested, and reviewed for security and licensing before submission. AI output is not evidence that code works.

## Commit guidance

Use concise, imperative, scoped commit messages. Examples:

- \`docs: clarify compositor and shell boundaries\`
- \`compositor: handle seat removal during input grab\`
- \`shell: expose panel focus navigation\`
- \`tests: cover workspace layout transitions\`

## Pull request checklist

Use the repository's [pull request template](.github/pull_request_template.md) and complete every relevant section.

- [ ] The change has a clear purpose and an appropriately limited scope.
- [ ] I have read and understood every changed line, including generated code.
- [ ] AI-generated or materially AI-modified code is disclosed, or I have stated that none is present.
- [ ] Formatting, linting, and relevant tests have been run; unavailable checks are marked **NOT RUN**.
- [ ] No credentials, private data, local machine paths or unrelated generated files were added.
- [ ] Dependencies, licences, error handling and recovery behavior have been reviewed.
- [ ] Performance impact has been measured when the change affects rendering, memory, startup or input latency.
- [ ] Documentation, examples, commands and links match the implementation.
- [ ] Markdown headings, links, tables, code blocks and image alternatives are accessible.
- [ ] GPL-3.0-only and third-party licensing requirements are preserved.

## Reporting performance

Include machine and workload details: distribution, kernel, CPU, GPU and driver, resolution, refresh rate, session type, measurement tool, warm-up period and repetition count. Distinguish PSS, RSS, cgroup memory and GPU memory. Do not compare measurements from different workloads as if they were equivalent. See [Performance](docs/PERFORMANCE.md).

## Security issues

Do not publish exploit details, credentials or sensitive vulnerability information in a public issue. Follow the repository's [security policy](SECURITY.md) and use GitHub's private vulnerability-reporting channel when available.