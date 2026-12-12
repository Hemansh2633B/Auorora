%bcond_without native
%global upstream 0.3.2-dev.1
Name:           aurora-desktop
Version:        0.3.2~dev.1
Release:        1%{?dist}
Summary:        Aurora Wayland compositor and desktop shell (experimental)
License:        GPL-3.0-only
URL:            https://github.com/Hemansh2633B/Auorora
Source0:        aurora-%{upstream}.tar.gz
Source1:        aurora-vendor.tar.gz
BuildRequires:  cargo rust gcc pkgconf-pkg-config pkgconfig(gtk4) pkgconfig(gtk4-layer-shell-0)
BuildRequires:  pkgconfig(wayland-server) pkgconfig(xkbcommon) pkgconfig(egl) pkgconfig(gl) pkgconfig(x11-xcb)
%if %{with native}
BuildRequires:  pkgconfig(libdrm) pkgconfig(gbm) pkgconfig(libinput) pkgconfig(libudev) pkgconfig(libseat)
%endif
Requires:       bash mesa-libEGL libxkbcommon xkeyboard-config

%description
A nested Wayland desktop preview and optional experimental single-card DRM backend.
The experimental session file is staged, not enabled in the login manager.

%package portal
Summary:        Interactive FileChooser backend for the Aurora session
Requires:       python3-gobject gtk3 xdg-desktop-portal %{name}-ui-common = %{version}-%{release}

%description portal
Optional GTK file selection backend. No screenshot or screen recording access.

%package notifications
Summary:        Optional notification toasts and center for Aurora
Requires:       python3-gobject gtk3 gtk-layer-shell glib2 %{name}-ui-common = %{version}-%{release}

%description notifications
User-session notification service with bounded, memory-only history.

%package config
Summary:        Aurora profile transaction service

%description config
Serialized per-user TOML service with shared Rust validation.

%package ui-common
Summary:        Shared style and profile bindings for transitional GTK clients
Requires:       python3-gobject %{name}-config = %{version}-%{release}

%description ui-common
Private modules used by the remaining Python GTK components, not by Settings1.

%package settings
Summary:        Per-user Aurora settings and system device controls
Requires:       python3-gobject gtk3 gtk4 python3-tomlkit %{name}-ui-common = %{version}-%{release}

%description settings
Unprivileged graphical settings, a serialized profile service and shared Rust validator.

%package xwayland
Summary:        Optional authenticated rootless X11 adapter
Requires:       xwayland-satellite xorg-x11-server-Xwayland /usr/bin/xdpyinfo

%description xwayland
Rootless X11 compatibility using the existing Wayland window policy.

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
%if %{with native}
cargo build --offline --locked --workspace --release
%else
cargo build --offline --locked --workspace --release --no-default-features
%endif

%install
install -Dm755 target/release/aurora-xwayland %{buildroot}%{_libexecdir}/aurora-xwayland
install -Dm755 target/release/aurora-config-check %{buildroot}%{_libexecdir}/aurora-config-check
install -Dm755 target/release/aurora-configd %{buildroot}%{_libexecdir}/aurora-configd
install -Dm755 target/release/display-editor %{buildroot}%{_libexecdir}/aurora/display-editor
install -Dm755 services/settings/aurora-status %{buildroot}%{_libexecdir}/aurora/aurora-status
install -Dm755 services/settings/aurora-settings %{buildroot}%{_libexecdir}/aurora/aurora-settings
install -Dm644 services/settings/pairing.py %{buildroot}%{_libexecdir}/aurora/pairing.py
install -Dm644 services/settings/audio.py %{buildroot}%{_libexecdir}/aurora/audio.py
install -Dm644 services/settings/providers.py %{buildroot}%{_libexecdir}/aurora/providers.py
mkdir -p %{buildroot}%{_bindir}
ln -s ../libexec/aurora/aurora-settings %{buildroot}%{_bindir}/aurora-settings
install -Dm644 services/settings/*.service %{buildroot}%{_datadir}/dbus-1/services/org.aurora.Settings1.service
install -Dm755 target/release/aurora-clipboard %{buildroot}%{_libexecdir}/aurora/aurora-clipboard
install -Dm644 services/settings/style.py %{buildroot}%{_libexecdir}/aurora/style.py
install -Dm644 services/settings/design.toml %{buildroot}%{_libexecdir}/aurora/design.toml
install -Dm644 services/settings/profile_client.py %{buildroot}%{_libexecdir}/aurora/profile_client.py
install -Dm644 services/settings/aurora-clipboard.desktop %{buildroot}%{_datadir}/applications/aurora-clipboard.desktop
install -Dm644 services/settings/aurora-settings.desktop %{buildroot}%{_datadir}/applications/aurora-settings.desktop
install -Dm755 services/notifications/aurora-notifications %{buildroot}%{_libexecdir}/aurora-notifications
install -Dm644 services/notifications/aurora-notifications.desktop %{buildroot}%{_datadir}/applications/aurora-notifications.desktop
install -Dm755 services/portal/aurora-portal %{buildroot}%{_libexecdir}/aurora-portal
install -Dm644 services/portal/aurora.portal %{buildroot}%{_datadir}/xdg-desktop-portal/portals/aurora.portal
install -Dm644 services/portal/aurora-portals.conf %{buildroot}%{_datadir}/xdg-desktop-portal/aurora-portals.conf
install -Dm644 services/portal/*.service %{buildroot}%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.aurora.service
install -Dm755 target/release/aurora-compositor %{buildroot}%{_bindir}/aurora-compositor
install -Dm755 target/release/aurora-shell %{buildroot}%{_bindir}/aurora-shell
install -Dm644 scripts/session-services.sh %{buildroot}%{_libexecdir}/aurora-session-services.sh
install -Dm755 scripts/run-integrated-preview.sh %{buildroot}%{_bindir}/aurora-integrated-preview
install -Dm755 scripts/run-nested-session.sh %{buildroot}%{_bindir}/aurora-nested-session
install -Dm644 examples/desktop.toml %{buildroot}%{_datadir}/aurora/examples/desktop.toml
%if %{with native}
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
%doc README.md docs
%{_bindir}/aurora-compositor
%{_bindir}/aurora-shell
%{_bindir}/aurora-nested-session
%{_bindir}/aurora-integrated-preview
%{_libexecdir}/aurora-session-services.sh
%if %{with native}
%{_bindir}/aurora-native-session
%endif
%{_datadir}/aurora/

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

%files settings
%license LICENSE
%{_libexecdir}/aurora/aurora-settings
%{_libexecdir}/aurora/aurora-status
%{_libexecdir}/aurora/display-editor
%{_libexecdir}/aurora/aurora-clipboard
%{_libexecdir}/aurora/providers.py
%{_libexecdir}/aurora/audio.py
%{_libexecdir}/aurora/pairing.py
%{_datadir}/applications/aurora-clipboard.desktop
%{_bindir}/aurora-settings
%{_datadir}/applications/aurora-settings.desktop

%files config
%license LICENSE
%{_libexecdir}/aurora-config-check
%{_libexecdir}/aurora-configd
%{_datadir}/dbus-1/services/org.aurora.Settings1.service

%files ui-common
%license LICENSE
%dir %{_libexecdir}/aurora
%{_libexecdir}/aurora/style.py
%{_libexecdir}/aurora/design.toml
%{_libexecdir}/aurora/profile_client.py

%files xwayland
%license LICENSE
%{_libexecdir}/aurora-xwayland
