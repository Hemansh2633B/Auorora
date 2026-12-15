#!/usr/bin/env bash
set -euo pipefail
dnf install -y 'pkgconfig(vte-2.91-gtk4)' 'pkgconfig(gtk4-layer-shell-0)' gtk4-devel git cargo rust gcc gcc-c++ make rpm-build redhat-rpm-config tar gzip findutils diffutils pkgconf-pkg-config 'pkgconfig(wayland-server)' 'pkgconfig(xkbcommon)' 'pkgconfig(egl)' 'pkgconfig(gl)' 'pkgconfig(x11-xcb)' 'pkgconfig(libdrm)' 'pkgconfig(gbm)' 'pkgconfig(libinput)' 'pkgconfig(libudev)' 'pkgconfig(libseat)'
