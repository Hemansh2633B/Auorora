# Fedora build and experimental installation

In 0.3.3 the native Settings RPM obsoletes the 0.3.2 `-ui-common` split. Install matching-version subpackages in one transaction. See [runtime policy and installed-package checks](PYTHON_RUNTIME_POLICY.md).


The package is for development/testing, not an official Fedora distribution package. The RPM is built from a committed source revision, locked crates and a deterministically archived vendor source. `rpmbuild` compiles with `--offline --locked`; downloading the vendor source during **preparation** still needs network access. Bit-identical rebuilds across different Rust/Fedora toolchains have not been established.

## 0.9 suite and selectable login

With a repository containing the matching candidate RPMs: `sudo dnf install aurora-desktop-suite`. With only local unsigned build artifacts, in the directory containing the matching binary RPMs use one transaction:

```bash
sudo dnf install ./aurora-desktop{,-suite,-session,-settings,-config,-portal,-notifications,-files,-terminal,-system-monitor}-0*.rpm
```

The base alone still does not install the Wayland login descriptor. See [native session and recovery](NATIVE_SESSION.md). XWayland is optional. The staged-only statements below describe older versions or the base without `-session`.

## Build

On Fedora 44, install the tools below using your normal package administration method. `pkgconfig(...)` names are Fedora RPM capabilities, so DNF resolves the right development subpackage for the release rather than assuming Debian package names.

```sh
dnf install git rust cargo gcc gcc-c++ make rpm-build redhat-rpm-config tar gzip findutils diffutils pkgconf-pkg-config \
  'pkgconfig(vte-2.91-gtk4)' 'pkgconfig(gtk4)' 'pkgconfig(gtk4-layer-shell-0)' 'pkgconfig(wayland-server)' 'pkgconfig(xkbcommon)' 'pkgconfig(x11-xcb)' 'pkgconfig(egl)' 'pkgconfig(gl)' \
  'pkgconfig(libdrm)' 'pkgconfig(gbm)' 'pkgconfig(libudev)' 'pkgconfig(libinput)' 'pkgconfig(libseat)'
# As the normal build user, from a clean committed checkout:
AURORA_RPM_DIR="$HOME/rpmbuild-aurora" scripts/build-fedora-rpm.sh
# A separate nested-only build, no native device/session backend in the binary:
AURORA_RPM_DIR="$HOME/rpmbuild-aurora-winit" scripts/build-fedora-rpm.sh --without native
```

The native development families include libdrm, Mesa GBM/EGL, systemd's libudev, libinput and libseat. RPM's ELF dependency generator supplies linked runtime requirements; EGL also needs the appropriate userspace graphics driver for the actual GPU. Other runtime pieces: Bash, xkeyboard-config, libxkbcommon (including libxkbcommon-x11 for winit under X11), Wayland client/server libraries and a valid user session. Install a system UI font for antialiased text (bitmap fallback exists). There is no Vulkan or XWayland runtime requirement. `rpm -qpR path/to/package.rpm` shows the resolved requirements.

## Optional native applications (0.4 development)

Build from a clean committed revision using the command above. The same build produces three independently installable application RPMs. For example, to install **only Terminal** from your own build on Fedora 44:

```sh
dnf install "$HOME"/rpmbuild-aurora/RPMS/*/aurora-desktop-terminal-0*.rpm
# In a graphical user session, not as root:
aurora-terminal
```

Substitute `files` or `system-monitor` for the other applications. These three RPMs do not require the Aurora compositor or a new login session. Use `rpm -qpR` on the matching files to inspect actual linked dependencies. GTK4 VTE is a Terminal dependency, not a Files, Monitor or base desktop requirement. Removing an app RPM removes its binary and desktop registration, not the user's files or settings. Installing Files does not make it the default handler. For installed compositor/bus diagnostics run `aurora-session-info` **inside** the Aurora session.

## Optional desktop packages (0.3 development)

The base RPM does **not** require the integration packages. The same build produces `aurora-desktop-{config,settings,notifications,portal,xwayland}`. Install desired local RPMs with DNF together with their local `-config` dependency. Settings can show “unavailable” without a Bluetooth adapter, PipeWire or other provider; the Settings split uses `pulseaudio-utils` for its optional PipeWire mixer client. Nothing changes system network or power policy on install. The session file is still staged. CI installs and removes all packages on Fedora 44 and uploads unsigned binary artifacts. Keep `.rpm` and `.service` files for the same revision together.

## Install and remove

```sh
dnf install "$HOME"/rpmbuild-aurora/RPMS/*/aurora-desktop-0*.rpm
# As the ordinary session user:
aurora-compositor --backend drm --diagnose
aurora-nested-session --config /usr/share/aurora/examples/desktop.toml
# From an appropriate active VT only, after reading HARDWARE_VALIDATION.md:
aurora-native-session --config /usr/share/aurora/examples/native.toml
```

Binaries and supervisors go under `/usr/bin`; samples go under `/usr/share/aurora/examples`. To customize, copy a sample to `$XDG_CONFIG_HOME/aurora/config.toml` (default `~/.config/aurora/config.toml`), or pass `--config`. Installing the package never overwrites user configuration. The experimental Wayland session entry is **staged** under `/usr/share/aurora/staging/`, **not installed** into `/usr/share/wayland-sessions/`. Do not make this your only way to log in. Keep a working VT/desktop for recovery. Uninstall with `dnf remove aurora-desktop`; user-created configurations and evidence directories are yours to retain/remove.

## Troubleshooting a missing libseat prerequisite

The checkout’s hardware recorder builds Aurora from source. Its pkg-config check is for development metadata (`libseat.pc`), not a test of logind, seatd, or DRM permissions. Run `scripts/test-native-session.sh --check-build-deps` from the checkout without taking a seat. On Fedora, `sudo dnf install pkgconf-pkg-config 'pkgconfig(libseat)'` installs the lookup tool and the package providing that module; `pkg-config --modversion libseat` should then print a version. Install build dependencies in the **same environment** that runs Cargo. If using an installed native RPM instead, use `/usr/bin/aurora-compositor --backend drm --diagnose` directly: no Cargo or `.pc` files are required.

## Seat setup

A typical Fedora login uses systemd-logind. Use a local, active graphical-capable seat and an unused VT; the nested session is the correct choice inside a running desktop. libseat selects the available backend; `LIBSEAT_BACKEND=logind` can explicitly select logind for diagnosis. A system **already configured** to authorize the user through seatd may use `LIBSEAT_BACKEND=seatd` from its local VT. A missing daemon, inactive/remote session, occupied seat or unsupported renderer is a failed precondition, not a reason to chmod device nodes, run the compositor as root or grant broad group membership.

Successful Fedora workflow runs publish the **unsigned experimental binary RPM** as `experimental-fedora-rpm` for seven days. Check the exact commit/run before trying it. This is not a signed Fedora repository or a hardware-support certification.

0.3.1 development upgrade evidence: [Fedora 44 CI on `5dd2c71`](https://github.com/Hemansh2633B/Auorora/actions/runs/48824366223) built the predecessor at `7f6cd9a` and the candidate from source, installed core + config then upgraded and added the optional subpackages. Removing optional packages left the compositor installed; uninstall preserved the synthetic profile digest. No display-manager session entry was activated. This is a package transaction, not a running-session upgrade or physical Fedora login test.

## 0.8 development upgrade gate

The Fedora 44 workflow builds the locked vendor archive and candidate RPMs once. `base-install`, `upgrade`, and `installed` consume that run's RPM artifact, not a rebuild in the test root. `upgrade` builds the previous **merged** 0.5 revision `b4991fb`, installs its base and applications, verifies the old installed RPM version, upgrades to `0.8.0~dev.1` and checks the new version and user config/data checksums before and after removal. The base-only transaction runs separately from the upgrade build dependencies. Replaying another revision's RPMs is diagnostic, not candidate qualification. No login-manager entry is enabled.
