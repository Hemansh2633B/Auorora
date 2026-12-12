# Aurora Development Guide

For the 0.3.2 service workspace install GTK4 development headers as well as the compositor headers. Run the [paired service fixtures](MIGRATION_TEST_RESULTS.md) on disposable buses. Keep reference Python clients out of production packages.


## Native development and CI

Run `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo build --locked --workspace`, `cargo test --locked --workspace` and `RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps`. Repeat with `--no-default-features` for nested-only. `PYTHON=/usr/bin/python3 AURORA_IDLE_SECONDS=125 scripts/test-nested-compositor.sh` keeps the original real-client gates. The [native CI job](../.github/workflows/native.yml) links native libraries and tests safe startup rejection, not a modeset. [Fedora RPM job](../.github/workflows/fedora.yml) builds offline from a locked vendor source. Never substitute a mocked framebuffer or qualifying hardware on the basis of these jobs.

## Nested desktop preview · 0.1.0-alpha

For the integrated compositor + client use [session startup and soak commands](SESSION_STARTUP.md). CI checks formatting, locked Clippy, workspace check/tests/docs and actual Xvfb host pixels, not merely socket existence. A failure in any older popup/interaction/workspace scenario still fails the gate.


## 1. Current repository state

The three-crate workspace contains pure policy (`aurora-core`), the Smithay 0.7.0 nested compositor and the SCTK shell. GitHub Actions has passed formatting, Clippy, workspace check, unit tests, and documentation on Ubuntu 24.04; `Cargo.lock` is committed. Run `scripts/test-nested-compositor.sh` for the headless native-client and pixel checks. It provisions a temporary host with Xvfb; no graphical login is required. See [Implementation status](IMPLEMENTATION_STATUS.md) for exact results and limitations.

Re-run the documented checks after code or dependency changes, and update the committed lockfile whenever dependency resolution changes.

### Developing workspace policy

Start tiled with `cargo run --locked -p aurora-compositor -- --config examples/tiling.toml`. Test layout partitions, membership, focus history and config validation in `aurora-core`; don't build fake Wayland resources to exercise pure policy. For adapter changes run the [nested test](COMPOSITOR_TESTING.md): `tests/nested/workspaces.py` drives the actual Winit seat, samples distinct SHM buffers on the host framebuffer, and prints `workspace metrics` as a CI notice. See [Window management](WINDOW_MANAGEMENT.md) for the geometry and visibility contracts.

## 2. Recommended development environment

Use a current stable Rust toolchain. The workspace declares Rust 1.80.1 as its package MSRV; CI uses stable, not a dedicated MSRV job.

A Linux development environment should provide the native libraries required by the selected Smithay backend. Exact package names differ across distributions.

Likely development requirements include:

- Rust toolchain and Cargo.
- C compiler and build tools.
- pkg-config.
- Wayland development libraries.
- libxkbcommon.
- libinput and libudev for the relevant backend.
- DRM/GBM/EGL development packages for direct rendering.
- seat/logind integration libraries as required by the chosen Smithay features.

Consult the Smithay and backend documentation before installing packages. Do not install every optional system library unless its feature is enabled.

## 3. Development sequence

1. Study Smithay's small examples and Anvil reference compositor.
2. Create the smallest workspace that builds.
3. Start a nested compositor backend.
4. Add one protocol or behavior at a time.
5. Add tests at the same time as state and layout logic.
6. Add a shell client only after normal windows work.
7. Integrate Linux services through adapters.
8. Add direct-session support after nested development is dependable.

## 4. Safe nested testing

The first compositor prototype should run inside an existing graphical session. This avoids taking over the physical display while the compositor is unstable.

Keep a known-good TTY or existing desktop session available during early direct-backend testing. Do not make the experimental compositor the default login session until recovery and shutdown have been tested.

Smithay Anvil documents nested and direct backend options. Use its current README and the selected Smithay release as the source of truth for exact backend flags.

## 5. Code organization

- Put reusable types and pure logic in small library crates.
- Keep executable entry points thin.
- Keep the compositor's event loop and display-critical path isolated.
- Put system integrations behind adapter traits or modules.
- Avoid circular crate dependencies.
- Do not allow shell crates to import compositor implementation internals.
- Share stable message types through a small protocol/core crate.
- Version external IPC separately from internal Rust types.

## 6. Quality checks

Once the workspace exists, add CI for:

    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace
    cargo check --workspace --all-targets

Add feature-specific checks if not all optional backend features can be built in one environment.

For documentation-only changes, verify Markdown links and heading anchors where practical.

## 7. Testing layers

### Unit tests

Use unit tests for:

- Window geometry.
- Tiling calculations.
- Focus policy.
- Workspace state.
- Keybinding parsing.
- Settings validation.
- Configuration migration.
- IPC message validation.

### Integration tests

Use a nested compositor to test:

- Client startup and shutdown.
- Window map/unmap.
- Focus changes.
- Configure and resize flows.
- Shell panel and launcher.
- Clipboard behavior.
- Notification requests.
- Service unavailable and permission-denied states.

### Hardware tests

Use physical hardware for:

- DRM/KMS.
- Seat acquisition/release.
- Multi-monitor.
- Hotplug.
- HiDPI.
- Suspend/resume.
- Hardware-accelerated buffers.
- GPU reset behavior.

CI without a GPU cannot establish direct-backend correctness.

## 8. CI policy

Initial pipeline:

1. Formatting.
2. Clippy.
3. Unit tests.
4. Workspace check/build.
5. Documentation link checks.
6. Nested compositor smoke tests when the runner supports a suitable display backend.
7. Hardware integration jobs separately, where available.

Pin the Rust toolchain and cache Cargo dependencies. Do not make a CI job pass by suppressing a failing test without documenting why.

## 9. Diagnostics

Provide a future `aurora-info` or `aurora-cli diagnostics` command that reports:

- Aurora version and commit.
- Kernel and distribution.
- Compositor backend.
- Renderer.
- Connected outputs and scale.
- Advertised Wayland protocol globals.
- Session service status.
- Relevant error-log locations.

Do not include private window titles, clipboard data, input contents, or tokens in diagnostics by default.

## 10. Performance workflow

For any performance-sensitive change:

1. Record the baseline commit and machine.
2. Run the documented benchmark scenario.
3. Record PSS, cgroup memory, CPU, and frame-time metrics separately.
4. Repeat the measurement.
5. Compare the same scenario after the change.
6. Explain noise, limitations, and any trade-offs.

Use [Performance](PERFORMANCE.md) for the benchmark specification.

## 11. Packaging and session integration

The first distribution target is Fedora. Packaging should eventually include:

- Compositor and shell binaries.
- Required user services.
- A Wayland session desktop entry.
- Default configuration and assets.
- Correct runtime dependencies.
- polkit/portal integration documentation.
- Uninstall and rollback instructions.

Do not overwrite the user's existing display manager, compositor, or desktop configuration during installation.
