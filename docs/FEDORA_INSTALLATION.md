# Fedora 44: build, install and remove Aurora

Aurora is a development package, not an official Fedora package. Keep a known-working login. Use administrator privileges for DNF transactions, **not** for building or running Aurora.

## Choose the installation you need

| Goal | Package(s) | Effect on the login chooser |
|---|---|---|
| Run one application on your existing desktop | `aurora-desktop-files`, `aurora-desktop-terminal` or `aurora-desktop-system-monitor` | None; these apps do not require the Aurora compositor. |
| Run the basic nested session | `aurora-desktop` | None. With a native build the base includes a staged descriptor under `/usr/share/aurora/staging/`. |
| Add only the experimental login | `aurora-desktop-session` and its base dependency | Adds **Aurora (experimental DRM session)**. Does not set it as the default. |
| Try the full desktop | `aurora-desktop-suite` | Pulls in the session plus Settings (including Welcome), config, notifications, portal, Files, Terminal and System Monitor. XWayland is a separate opt-in. |

The session and suite splits require a **native-enabled** build. All RPMs in a transaction should come from the same build. The [RPM spec](../packaging/fedora/aurora.spec) lists the exact dependencies and file ownership.

## Verify a CI candidate

Download `experimental-fedora-rpm` from the Fedora workflow for the proposed commit and extract it into an empty directory. On Fedora, from a checkout of that exact commit, run:

```sh
python3 scripts/fedora-candidate.py verify /path/to/extracted-artifact
```

`candidate.json` identifies the source SHA, `Cargo.lock` digest and each of the eleven installable RPMs by NEVRA, size and SHA-256. Keep the workflow run URL, artifact ID and manifest digest with the qualification record. Verification checks consistency with the checkout and package bytes; it is **not** a publisher signature. CI artifacts are unsigned development builds. Do not disable signature checks for public repositories. An installed replay of older RPMs is not a new candidate build.

## Install the suite

If a repository containing the matching Aurora RPMs is already configured:

```sh
sudo dnf install aurora-desktop-suite
```

For **local artifacts**, open Bash in the directory containing the matching binary RPMs for your architecture. DNF must see the local dependency RPMs as well as the metapackage:

```bash
sudo dnf install ./aurora-desktop{,-suite,-session,-settings,-config,-portal,-notifications,-files,-terminal,-system-monitor}-0*.rpm
```

For Terminal alone use `sudo dnf install ./aurora-desktop-terminal-0*.rpm` instead. A successful [Fedora workflow](../.github/workflows/fedora.yml) publishes unsigned binary RPMs in `experimental-fedora-rpm` with seven-day retention. Verify the source and workflow revision before using artifacts; alternatively build your own below.

## Try it and check what was installed

From an ordinary graphical session, a base install can run `aurora-nested-session --config /usr/share/aurora/examples/desktop.toml`. With the suite installed, use the integrated preview to try GTK and the optional services without signing out:

```bash
preview_files=$(mktemp -d -- "$HOME/aurora-preview-files.XXXXXXXX")
AURORA_DESKTOP_DIR="$preview_files" AURORA_GTK_SHELL=1 \
  aurora-integrated-preview --config /usr/share/aurora/examples/desktop.toml
```

Use Ctrl+C to stop the preview. Files in `$preview_files` remain yours. For a real login use the [native session and recovery guide](NATIVE_SESSION.md). Select the shell for subsequent logins in **Settings → Appearance**; the normal per-user profile is `$XDG_CONFIG_HOME/aurora/config.toml` (by default `~/.config/aurora/config.toml`).

```sh
rpm -q aurora-desktop aurora-desktop-session aurora-desktop-suite
rpm -qf /usr/share/wayland-sessions/aurora-experimental.desktop
```

With the suite, the second command should name `aurora-desktop-session`; absence of the file is expected for base-only installs. Inside Aurora, `aurora-session-info --compositor-only` reports the build revision and whether the active compositor can be reached. `aurora-compositor --backend drm --diagnose` is a diagnostic, not a physical scanout test.

## Verify the session and helper paths

The [descriptor](../packaging/fedora/aurora-experimental.desktop) declares both `Exec` and `TryExec` as `/usr/bin/aurora-native-session`. The base owns that supervisor in a native build; the session split owns the chooser entry. `DesktopNames=Aurora;X-Aurora;` preserves portal selection and matches the service entries’ `OnlyShowIn=X-Aurora;`. The standalone app entries are not restricted to that desktop.

```sh
rpm -qf /usr/bin/aurora-native-session /usr/share/wayland-sessions/aurora-experimental.desktop
rpm -qf /usr/bin/aurora-settings /usr/libexec/aurora/aurora-settings
rpm -qf /usr/libexec/aurora-configd /usr/libexec/aurora-portal
```

Run those queries after installing the suite; a missing optional helper is expected on base alone. `aurora-settings` is a symlink to the settings split’s libexec binary. [Applications](APPLICATIONS.md) maps the other helpers and the independent clients. The suite requires matching subpackage versions; it neither installs a systemd session unit nor changes `/etc` to force a default login. The CI fixture trusts its own unsigned local artifact repository only; do not turn off signature checks globally.

## Build

On Fedora 44 install the packages in [the workflow's build-dependency list](../.github/scripts/fedora-build-deps.sh). The following shell commands run from a clean, committed checkout:

```sh
sudo bash .github/scripts/fedora-build-deps.sh
# As your normal user:
AURORA_RPM_DIR="$HOME/rpmbuild-aurora" scripts/build-fedora-rpm.sh
```

Look under `$HOME/rpmbuild-aurora/RPMS/` for the architecture directory. The helper archives `HEAD` and vendors locked dependencies; this preparation needs network access. `rpmbuild` then compiles offline. Use `scripts/build-fedora-rpm.sh --without native` in a **separate** `AURORA_RPM_DIR` if you only need the Winit build. Bit-identical builds across toolchains are not established.

If a source build cannot find `libseat.pc`, run `scripts/test-native-session.sh --check-build-deps` and `pkg-config --modversion libseat` **in the build environment**. A packaged binary does not need Cargo or development `.pc` files. A failed seat acquisition at runtime is a different problem: use a local active seat with logind or an already-authorized seatd setup. Do not change device permissions to bypass a denial.

## Upgrade and remove

Upgrade matching subpackages together, outside the Aurora session. Installing a new RPM does not restart a running compositor with the new code. Sign in again and check the printed revision. The [Fedora upgrade fixture](../.github/workflows/fedora.yml) starts with the previous merged development build and checks synthetic user config and data across upgrade and removal; see [qualification](QUALIFICATION_0.9.md) for observed runs.

To remove the login entry, sign in to your other desktop, run `sudo dnf remove aurora-desktop-session` and **review the proposed transaction**. Removing the required session split can also remove the suite metapackage. Removing only the metapackage need not remove the session split. Verify the entry is gone with `test ! -e /usr/share/wayland-sessions/aurora-experimental.desktop`. Removing RPMs is not a request to erase your profile or desktop files.

## 0.10 development transaction

The 0.10 candidate uses RPM `0.10.0~dev.1` and Cargo `0.10.0-dev.1`. The upgrade job now builds the actual merged **0.9** predecessor `0ce4d54b6033aa8a107c205d9688822d450ab32c` and verifies config and data hashes after upgrade/removal. The independent Settings install includes its matching config split, not the compositor or a chooser entry. Prefix/glob examples above still apply: use a directory containing only one matching build. Interrupted transactions and a real display-manager login remain separate gates; never test those on your only usable login.
