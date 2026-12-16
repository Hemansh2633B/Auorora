%bcond_without native
%global upstream 1.0.0-rc.1
Name:           aurora-desktop
Version:        1.0.0~rc.1
Release:        1%{?dist}
Summary:        Aurora Wayland compositor and desktop shell (experimental)
License:        GPL-3.0-only
URL:            https://github.com/Hemansh2633B/Auorora
Source0:        aurora-%{upstream}.tar.gz
Source1:        aurora-vendor.tar.gz
BuildRequires:  pkgconfig(vte-2.91-gtk4)
BuildRequires:  cargo rust gcc pkgconf-pkg-config pkgconfig(gtk4) pkgconfig(gtk4-layer-shell-0)
BuildRequires:  pkgconfig(wayland-server) pkgconfig(xkbcommon) pkgconfig(egl) pkgconfig(gl) pkgconfig(x11-xcb)
%if %{with native}
BuildRequires:  pkgconfig(libdrm) pkgconfig(gbm) pkgconfig(libinput) pkgconfig(libudev) pkgconfig(libseat)
%endif
Requires:       bash /usr/bin/gio mesa-libEGL libxkbcommon libxkbcommon-x11 xkeyboard-config

%description
A nested Wayland desktop preview and optional experimental single-card DRM backend.
The native-enabled base stages a sample session file. Install the optional
session subpackage to register the chooser entry without setting a default.

%if %{with native}
%package session
Summary: Selectable experimental Wayland session for Aurora
Requires: %{name} = %{version}-%{release}
Requires: %{name}-terminal = %{version}-%{release}

%description session
Registers the session and includes Aurora Terminal in its application launcher
without changing any display-manager defaults.

%package suite
Summary: Everyday Aurora desktop and applications
Requires: %{name}-session = %{version}-%{release}
Requires: %{name}-settings = %{version}-%{release}
Requires: %{name}-config = %{version}-%{release}
Requires: %{name}-portal = %{version}-%{release}
Requires: %{name}-notifications = %{version}-%{release}
Requires: %{name}-files = %{version}-%{release}
Requires: %{name}-terminal = %{version}-%{release}
Requires: %{name}-system-monitor = %{version}-%{release}

%description suite
Install the native session and first-party graphical desktop together.
%endif

%package portal
Summary:        Interactive FileChooser backend for the Aurora session
Requires:       gtk4 xdg-desktop-portal %{name}-config = %{version}-%{release}

%description portal
Optional GTK file selection backend. No screenshot or screen recording access.

%package notifications
Summary:        Optional notification toasts and center for Aurora
Requires:       gtk4 glib2 %{name}-config = %{version}-%{release}

%description notifications
User-session notification service with bounded, memory-only history.

%package config
Summary:        Aurora profile transaction service

%description config
Serialized per-user TOML service with shared Rust validation.

%package settings
Summary:        Per-user Aurora settings and system device controls
Obsoletes:      %{name}-ui-common < %{version}-%{release}
Requires:       gtk4 pulseaudio-utils %{name}-config = %{version}-%{release}

%description settings
Unprivileged graphical settings, a serialized profile service and shared Rust validator.

%package xwayland
Summary:        Optional authenticated rootless X11 adapter
Requires:       xwayland-satellite xorg-x11-server-Xwayland /usr/bin/xdpyinfo

%description xwayland
Rootless X11 compatibility using the existing Wayland window policy.

%package files
Summary: Browse folders and manage files
Recommends: gvfs

%description files
Browse folders and manage files using a native GTK4 application.

%package terminal
Summary: Open an interactive shell

%description terminal
Open an interactive shell using a native GTK4 application.

%package system-monitor
Summary: Inspect processes and system resources

%description system-monitor
Inspect processes and system resources using a native GTK4 application.

%prep
%autosetup -n aurora-%{upstream} -a 1
mkdir -p .cargo
cat > .cargo/config.toml <<'CFG'
[source.crates-io]
replace-with = "vendored-sources"
[source.vendored-sources]
directory = "vendor"
CFG

%build
%{?aurora_revision:export AURORA_BUILD_REVISION=%{aurora_revision}}
%if %{with native}
cargo build --offline --locked --workspace --release
%else
cargo build --offline --locked --workspace --release --no-default-features
%endif

%install
install -Dm755 target/release/aurora-welcome %{buildroot}%{_bindir}/aurora-welcome
install -Dm644 services/settings/org.aurora.Welcome.desktop %{buildroot}%{_datadir}/applications/org.aurora.Welcome.desktop
install -d %{buildroot}%{_datadir}/aurora/wallpapers
install -m644 wallpapers/aurora-polar.png wallpapers/aurora-alpine.png wallpapers/aurora-ember.png %{buildroot}%{_datadir}/aurora/wallpapers/
install -d %{buildroot}%{_datadir}/icons/hicolor/scalable/apps
install -m644 icons/hicolor/scalable/apps/*.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/
install -Dm644 services/session/aurora-login@.target %{buildroot}%{_prefix}/lib/systemd/user/aurora-login@.target
install -Dm755 target/release/aurora-sessionctl %{buildroot}%{_bindir}/aurora-sessionctl
install -Dm755 target/release/aurora-session-info %{buildroot}%{_bindir}/aurora-session-info
install -Dm755 target/release/aurora-files %{buildroot}%{_bindir}/aurora-files
install -Dm644 crates/aurora-files/org.aurora.Files.desktop %{buildroot}%{_datadir}/applications/org.aurora.Files.desktop
install -Dm755 target/release/aurora-terminal %{buildroot}%{_bindir}/aurora-terminal
install -Dm644 crates/aurora-terminal/org.aurora.Terminal.desktop %{buildroot}%{_datadir}/applications/org.aurora.Terminal.desktop
install -Dm755 target/release/aurora-system-monitor %{buildroot}%{_bindir}/aurora-system-monitor
install -Dm644 crates/aurora-system-monitor/org.aurora.SystemMonitor.desktop %{buildroot}%{_datadir}/applications/org.aurora.SystemMonitor.desktop
install -Dm755 target/release/aurora-xwayland %{buildroot}%{_libexecdir}/aurora-xwayland
install -Dm755 target/release/aurora-config-check %{buildroot}%{_libexecdir}/aurora-config-check
install -Dm755 target/release/aurora-configd %{buildroot}%{_libexecdir}/aurora-configd
install -Dm755 target/release/display-editor %{buildroot}%{_libexecdir}/aurora/display-editor
install -Dm755 target/release/aurora-compat-info %{buildroot}%{_bindir}/aurora-compat-info
install -Dm755 target/release/aurora-hotkeys %{buildroot}%{_libexecdir}/aurora/aurora-hotkeys
install -Dm755 target/release/aurora-status %{buildroot}%{_libexecdir}/aurora/aurora-status
install -Dm755 target/release/aurora-settings %{buildroot}%{_libexecdir}/aurora/aurora-settings
mkdir -p %{buildroot}%{_bindir}
ln -s ../libexec/aurora/aurora-settings %{buildroot}%{_bindir}/aurora-settings
install -Dm644 services/settings/*.service %{buildroot}%{_datadir}/dbus-1/services/org.aurora.Settings1.service
install -Dm755 target/release/aurora-clipboard %{buildroot}%{_libexecdir}/aurora/aurora-clipboard
install -Dm644 services/settings/aurora-clipboard.desktop %{buildroot}%{_datadir}/applications/aurora-clipboard.desktop
install -Dm644 services/settings/aurora-settings.desktop %{buildroot}%{_datadir}/applications/aurora-settings.desktop
install -Dm755 target/release/aurora-notifications %{buildroot}%{_libexecdir}/aurora-notifications
install -Dm644 services/notifications/aurora-notifications.desktop %{buildroot}%{_datadir}/applications/aurora-notifications.desktop
install -Dm755 target/release/aurora-portal %{buildroot}%{_libexecdir}/aurora-portal
install -Dm644 services/portal/aurora.portal %{buildroot}%{_datadir}/xdg-desktop-portal/portals/aurora.portal
install -Dm644 services/portal/aurora-portals.conf %{buildroot}%{_datadir}/xdg-desktop-portal/aurora-portals.conf
install -Dm644 services/portal/*.service %{buildroot}%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.aurora.service
install -Dm755 target/release/aurora-compositor %{buildroot}%{_bindir}/aurora-compositor
install -Dm755 target/release/aurora-gtk-shell %{buildroot}%{_bindir}/aurora-gtk-shell
install -Dm755 target/release/aurora-shell %{buildroot}%{_bindir}/aurora-shell
install -Dm644 scripts/session-services.sh %{buildroot}%{_libexecdir}/aurora-session-services.sh
install -Dm755 scripts/run-integrated-preview.sh %{buildroot}%{_bindir}/aurora-integrated-preview
install -Dm755 scripts/run-nested-session.sh %{buildroot}%{_bindir}/aurora-nested-session
install -Dm644 examples/desktop.toml %{buildroot}%{_datadir}/aurora/examples/desktop.toml
%if %{with native}
install -Dm644 packaging/fedora/aurora-experimental.desktop %{buildroot}%{_datadir}/wayland-sessions/aurora-experimental.desktop
install -Dm755 scripts/run-native-session.sh %{buildroot}%{_bindir}/aurora-native-session
install -Dm644 examples/native.toml %{buildroot}%{_datadir}/aurora/examples/native.toml
install -Dm644 packaging/fedora/aurora-experimental.desktop %{buildroot}%{_datadir}/aurora/staging/aurora-experimental.desktop
%endif

# Preserve bundled crate license notices in the installed offline build.
mkdir -p .license-staging
find vendor -type f \( -iname 'LICENSE*' -o -iname 'COPYING*' -o -iname 'NOTICE*' \) -exec cp --parents '{}' --target-directory=.license-staging ';'
install -d %{buildroot}%{_licensedir}/%{name}
cp -a .license-staging/vendor %{buildroot}%{_licensedir}/%{name}/

%check
target/release/aurora-compositor --backend winit --diagnose

%files
%license LICENSE crates/aurora-shell/NOTICE
%license %{_licensedir}/%{name}/vendor
%doc README.md CHANGELOG.md CONTRIBUTING.md docs
%{_prefix}/lib/systemd/user/aurora-login@.target
%{_bindir}/aurora-sessionctl
%{_bindir}/aurora-session-info
%{_bindir}/aurora-compositor
%{_bindir}/aurora-gtk-shell
%{_bindir}/aurora-shell
%{_bindir}/aurora-nested-session
%{_bindir}/aurora-integrated-preview
%{_libexecdir}/aurora-session-services.sh
%if %{with native}
%{_bindir}/aurora-native-session
%endif
%{_datadir}/aurora/
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Aurora.svg
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Compositor.svg
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Portal.svg

%files files
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Files.svg
%license LICENSE
%{_bindir}/aurora-files
%{_datadir}/applications/org.aurora.Files.desktop

%files terminal
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Terminal.svg
%license LICENSE
%{_bindir}/aurora-terminal
%{_datadir}/applications/org.aurora.Terminal.desktop

%files system-monitor
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.SystemMonitor.svg
%license LICENSE
%{_bindir}/aurora-system-monitor
%{_datadir}/applications/org.aurora.SystemMonitor.desktop

%files portal
%license LICENSE
%{_libexecdir}/aurora-portal
%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.aurora.service
%{_datadir}/xdg-desktop-portal/portals/aurora.portal
%{_datadir}/xdg-desktop-portal/aurora-portals.conf

%files notifications
%license LICENSE
%{_libexecdir}/aurora-notifications
%{_datadir}/applications/aurora-notifications.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Notifications.svg

%files settings
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Welcome.svg
%{_bindir}/aurora-welcome
%{_datadir}/applications/org.aurora.Welcome.desktop
%license LICENSE
%{_libexecdir}/aurora/aurora-settings
%{_bindir}/aurora-compat-info
%{_libexecdir}/aurora/aurora-hotkeys
%{_libexecdir}/aurora/aurora-status
%{_libexecdir}/aurora/display-editor
%{_libexecdir}/aurora/aurora-clipboard
%{_datadir}/applications/aurora-clipboard.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Clipboard.svg
%{_bindir}/aurora-settings
%{_datadir}/applications/aurora-settings.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Settings.svg
%{_datadir}/icons/hicolor/scalable/apps/org.aurora.Display.svg

%files config
%license LICENSE
%{_libexecdir}/aurora-config-check
%{_libexecdir}/aurora-configd
%{_datadir}/dbus-1/services/org.aurora.Settings1.service

%files xwayland
%license LICENSE
%{_libexecdir}/aurora-xwayland

%if %{with native}
%files session
%{_datadir}/wayland-sessions/aurora-experimental.desktop

%files suite
%license LICENSE
%endif
