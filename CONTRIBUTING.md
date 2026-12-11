# Contributing to Aurora

Thank you for your interest in Aurora. The project is at the architecture and planning stage, so early contributions should prioritize sound interfaces, reproducibility, documentation, and small demonstrable increments.

## Before starting

1. Read the [README](README.md).
2. Read [Architecture](docs/ARCHITECTURE.md) and [Development](docs/DEVELOPMENT.md).
3. Check the roadmap and open issues before beginning duplicate work.
4. For a cross-component change, propose an architecture decision before implementing it.

## Contribution principles

- Keep changes focused and reviewable.
- Do not claim a feature is complete without tests or a clearly documented limitation.
- Do not add a dependency without explaining why it is needed and considering its build and runtime cost.
- Do not introduce a second async runtime into the compositor event loop.
- Do not bypass Linux authorization mechanisms or run desktop components as root.
- Prefer standard Wayland and freedesktop protocols over private protocols.
- Add tests for parsing, state transitions, layout calculations, protocol handling, and failure paths.
- Update documentation when an interface, dependency, configuration key, or behavior changes.

## Rust conventions

Use the repository's pinned toolchain once it is established. Before that, use a current stable Rust toolchain and record the exact version used when reporting build results.

Run the checks applicable to the crate:

    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace

A complete workspace build command will be documented when the workspace exists. Do not report commands as passing unless they were actually run.

## Commit guidance

Prefer imperative, scoped commit messages, for example:

- docs: define compositor and shell boundaries
- compositor: add nested backend bootstrap
- shell: add layer-shell panel prototype
- tests: cover workspace layout transitions

## Pull request checklist

- [ ] Scope is focused and linked to an issue or design decision where appropriate.
- [ ] Formatting, linting, and relevant tests pass.
- [ ] No credentials, personal data, or machine-specific paths were added.
- [ ] Runtime dependencies and their purpose are documented.
- [ ] Error handling and recovery behavior are addressed.
- [ ] Performance impact has been measured when the change affects rendering, memory, or startup.
- [ ] Documentation and examples match the implementation.
- [ ] The change preserves GPL-3.0 licensing compatibility.

## Reporting performance

Include machine details, kernel version, GPU and driver, resolution, refresh rate, session state, measurement tool, warm-up period, and number of repetitions. Distinguish PSS, RSS, cgroup memory, and GPU memory. See [Performance](docs/PERFORMANCE.md).

## Security issues

Do not publish exploit details or sensitive vulnerability information in a public issue. Follow the repository owner's private security-reporting process when one is configured. Until then, contact the maintainer privately through an appropriate GitHub security channel.
