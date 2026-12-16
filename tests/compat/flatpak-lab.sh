#!/usr/bin/env bash
# Operator-assisted acceptance on a disposable graphical Aurora login. The SDK
# and matching Platform must already be installed; never add a remote or grant home.
set -euo pipefail
branch=${1:?pass installed org.freedesktop.Sdk/Platform branch}
app=org.example.AuroraPortalProbe
if flatpak info "$app" &>/dev/null; then echo 'Refusing to replace an installed probe' >&2; exit 1; fi
root=$(mktemp -d); installed=0
cleanup(){ if ((installed)); then flatpak --user uninstall -y "$app"; fi; rm -rf -- "$root"; }
trap cleanup EXIT
flatpak build-init "$root/build" "$app" org.freedesktop.Sdk org.freedesktop.Platform "$branch"
install -Dm644 "$(dirname "$0")/portal-sandbox.c" "$root/build/files/src/probe.c"
flatpak build "$root/build" sh -ec 'mkdir -p /app/bin; cc -Wall -Wextra -Werror /app/src/probe.c $(pkg-config --cflags --libs gio-2.0) -o /app/bin/probe'
rm -rf "$root/build/files/src"
flatpak build-finish --command=probe "$root/build"
flatpak build-export "$root/repo" "$root/build"
flatpak build-bundle "$root/repo" "$root/probe.flatpak" "$app"
flatpak --user install --bundle --no-deps -y "$root/probe.flatpak"; installed=1
printf 'Cancel the next chooser (do not select a file).\n'
flatpak run "$app" cancel
printf 'Aurora portal fixture\n' >"$root/document.txt"
printf 'Select this test document in the next chooser: %s\n' "$root/document.txt"
flatpak run "$app" open
printf 'PASS: user cancellation and reading a document grant inside Flatpak\n'
