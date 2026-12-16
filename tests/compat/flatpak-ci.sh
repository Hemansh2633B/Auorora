#!/usr/bin/env bash
# Offline ostree fixtures, system Flatpak/bwrap, real document portal and FUSE.
# No runtime remotes, home permission, sandbox override or userns policy change.
set -euo pipefail
(( EUID != 0 )) || { echo 'Use a non-root disposable test user' >&2; exit 1; }
cd "$(dirname "$0")/../.."
backend=$(realpath "${1:?pass a built aurora-portal}"); test -x "$backend"
# The public frontend returns a URI rooted at the host document mount. Flatpak
# mounts the app view at /run/user/UID/doc inside the sandbox. Use the same
# canonical path on both sides, never an existing graphical user's runtime.
[[ ${XDG_RUNTIME_DIR:-} == /run/user/$(id -u) && -d $XDG_RUNTIME_DIR && ! -L $XDG_RUNTIME_DIR && -O $XDG_RUNTIME_DIR && $(stat -c %a "$XDG_RUNTIME_DIR") == 700 && -z $(ls -A "$XDG_RUNTIME_DIR") ]] || {
  echo 'An empty canonical mode-0700 runtime for a disposable user is required' >&2; exit 1;
}
umask 077
root=$(mktemp -d)
cleanup(){ if mountpoint -q "$XDG_RUNTIME_DIR/doc"; then fusermount3 -uz "$XDG_RUNTIME_DIR/doc"; fi; rm -rf --one-file-system -- "$root"; }
trap cleanup EXIT
export HOME=$root/home XDG_DATA_HOME=$root/data XDG_CONFIG_HOME=$root/config XDG_CACHE_HOME=$root/cache FLATPAK_USER_DIR=$root/installation
export XDG_CURRENT_DESKTOP=Aurora:X-Aurora XDG_DESKTOP_PORTAL_DIR=$root/portals LC_ALL=C.UTF-8 GTK_USE_PORTAL=0 GDK_BACKEND=x11 GSETTINGS_BACKEND=memory
unset DBUS_SESSION_BUS_ADDRESS WAYLAND_DISPLAY WAYLAND_SOCKET FLATPAK_ID LD_PRELOAD
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME/dbus-1/services" "$XDG_CONFIG_HOME/xdg-desktop-portal" "$XDG_DESKTOP_PORTAL_DIR"
cp services/portal/{aurora.portal,aurora-portals.conf} "$XDG_DESKTOP_PORTAL_DIR/"
cp services/portal/aurora-portals.conf "$XDG_CONFIG_HOME/xdg-desktop-portal/"
sed "s|^Exec=.*|Exec=$backend|" services/portal/*.service > "$XDG_DATA_HOME/dbus-1/services/org.freedesktop.impl.portal.desktop.aurora.service"
app=org.example.AuroraPortalProbe
runtime=org.example.AuroraProbePlatform
mkdir -p "$root/platform"/{files,usr/bin,usr/lib} "$root/app/files/bin"
printf '[Runtime]\nname=%s\n' "$runtime" >"$root/platform/metadata"
ldconfig=$(command -v ldconfig || printf /sbin/ldconfig); [[ ! -x /sbin/ldconfig.real ]] || ldconfig=/sbin/ldconfig.real
cp "$ldconfig" "$root/platform/usr/bin/ldconfig"
# The implementation under test is the desktop service, not a distribution SDK.
# Only stage ldd output of our own freshly built fixed executable.
cc -Wall -Wextra -Werror tests/compat/portal-sandbox.c $(pkg-config --cflags --libs gio-2.0) -o "$root/app/files/bin/probe"
ldd "$root/app/files/bin/probe" | awk '{for(i=1;i<=NF;i++) if ($i ~ /^\//) print $i}' | sort -u | while read -r lib; do cp -L "$lib" "$root/platform/usr/lib/"; done
ln -s lib "$root/platform/usr/lib64"
arch=$(flatpak --default-arch)
printf '[Application]\nname=%s\nruntime=%s/%s/stable\ncommand=probe\n' "$app" "$runtime" "$arch" >"$root/app/metadata"
flatpak build-export --runtime "$root/repo" "$root/platform" stable
flatpak build-finish --command=probe "$root/app"
flatpak build-export "$root/repo" "$root/app" stable
flatpak build-bundle --runtime "$root/repo" "$root/runtime.flatpak" "$runtime" stable
flatpak build-bundle "$root/repo" "$root/app.flatpak" "$app" stable
flatpak --user install --bundle --no-deps -y "$root/runtime.flatpak"
flatpak --user install --bundle --no-deps -y "$root/app.flatpak"
timeout 90 xvfb-run -a dbus-run-session -- /usr/bin/python3 tests/compat/flatpak-dialog.py "$app"
