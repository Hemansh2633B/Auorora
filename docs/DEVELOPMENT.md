# Develop and test Aurora

These instructions apply to the current development workspace; the exact compiler and dependency requirements remain defined by the manifests and CI. Run these commands from the checkout as your normal user. Use current stable Rust with rustfmt and Clippy, Git, a C compiler, pkg-config and Python 3.10+. For Fedora 44 use [Build](FEDORA_INSTALLATION.md#build); for Ubuntu 24.04 consult the package and GTK layer-shell steps in [Rust CI](../.github/workflows/ci.yml). Install system packages as administrator; **never** build the workspace or start a seat as root.

## Pick a build

```sh
# Winit-only compositor; no KMS dependencies
cargo build --locked --no-default-features -p aurora-compositor
# Full workspace including the default native feature and GTK clients
cargo build --locked --workspace
```

The compositor defaults to Winit at runtime even when native support is compiled. Use [the disposable integrated preview](../README.md#try-the-gtk-desktop-without-changing-your-login) to test shell and apps together. Ctrl+C in the launching terminal stops the supervisor. To retain the supervisor logs after exit, set `AURORA_PREVIEW_LOG_DIR` to a new private directory before starting the preview; inspect `shell.log` and `compositor.log` there. Use `aurora-session-info --input` **inside the session** for a private snapshot, not a capture of typed keys. For a native session follow [the VT precautions](NATIVE_SESSION.md).

## Verify a change

```sh
python3 scripts/check-doc-links.py
python3 -m unittest discover -s tests -p 'test_doc_links.py'
git ls-files -z '*.sh' | xargs -0 -n1 bash -n
cargo fmt --all -- --check
cargo clippy --locked --no-default-features --workspace --all-targets -- -D warnings
cargo check --locked --no-default-features --workspace --all-targets
cargo test --locked --no-default-features --workspace
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-default-features --workspace --no-deps
```

Repeat the Clippy, build, test and rustdoc commands **without** `--no-default-features` for [native CI](../.github/workflows/native.yml). The link checker scans tracked Markdown: stage new pages before running it. It checks paths, not external availability or the truth of feature claims.

| Change | Next check and prerequisites |
|---|---|
| Window lifecycle, layouts, bindings | `cargo test --locked -p aurora-core`; then `PYTHON=/usr/bin/python3 scripts/test-nested-compositor.sh` in the Xvfb/Mesa environment from Rust CI. The latter compiles a real Wayland test client. |
| Shell or application | Build the nested workspace; `xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' /usr/bin/python3 tests/apps/session.py --output /tmp/aurora-review --shell-review` on a disposable X11 test host. Full suite/soaks: [applications workflow](../.github/workflows/applications.yml). |
| Profile, device, portal | `scripts/test-settings.sh`, `scripts/test-device-pages.sh`, `scripts/test-portal.sh`; use the private buses, virtual audio and distro Python dependencies provisioned by [CI](../.github/workflows/ci.yml). Don't point mutation fixtures at login services. |
| RPM/installed paths | `rpmspec -P packaging/fedora/aurora.spec` on Fedora with RPM build macros; `scripts/build-fedora-rpm.sh` from committed HEAD. [Fedora CI](../.github/workflows/fedora.yml) tests the resulting binaries, not target/debug. |

## Extending the desktop

- **App:** add its crate to the workspace, use an appropriate GTK application ID and a matching desktop entry, and keep the app independently launchable where possible. Update `%install`, `%files`, dependencies, artifact lists and base/installed/upgrade tests together. Add the hicolor SVG and check its `Icon=` basename. Document the result in [Applications](APPLICATIONS.md) and the [icon guide](../icons/README.md).
- **D-Bus service:** specify the interface, owning bus, executable and activation policy. Validate sender, bounds, stale revisions and cancellation. Install the descriptor in the owning RPM; exercise no owner, replacement and denial on a private bus. Don't create an activation file that takes over another desktop's service.
- **Shortcut:** use `crates/aurora-core/src/bindings.rs` for validated action/chord definitions; `function_row.rs` for established Linux/XKB names. Route one seat decision, not duplicate shell key handlers. Test conflict, forwarding and paired release; update [shortcuts](KEYBOARD_SHORTCUTS.md).
- **Device capability:** discover it from the existing provider, scope writes to the current owner/device, and read back state. Put blocking service work off calloop. Add disappearance/denial and recovery tests. Record any real machine separately in [hardware validation](HARDWARE_VALIDATION.md).

Submit the exact SHA, commands and results, including gaps. See [Contributing](../CONTRIBUTING.md) and the [documentation policy](DOCUMENTATION_POLICY.md).
