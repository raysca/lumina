#!/usr/bin/env bash
# Installs the Fedora packages Lumina needs to build, test, smoke-test,
# and package as an RPM. CI and local container runs both use this script.
set -euo pipefail

SUDO=""
if [[ "$(id -u)" -ne 0 ]]; then
    SUDO="sudo"
fi

$SUDO dnf install -y \
    gcc gcc-c++ pkgconf-pkg-config rpm-build \
    libxkbcommon-devel libxkbcommon-x11-devel wayland-devel \
    libX11-devel libxcb-devel xcb-util-devel xcb-util-image-devel \
    xcb-util-keysyms-devel xcb-util-renderutil-devel xcb-util-wm-devel \
    xcb-util-cursor-devel libXi-devel libXcursor-devel \
    libXrandr-devel libXinerama-devel libXext-devel libXrender-devel \
    alsa-lib-devel systemd-devel vulkan-loader-devel mesa-vulkan-drivers \
    fontconfig-devel freetype-devel gtk3-devel glib2-devel \
    cairo-devel pango-devel gdk-pixbuf2-devel \
    gstreamer1-devel gstreamer1-plugins-base-devel \
    gstreamer1-plugins-base gstreamer1-plugins-good ffmpeg-free \
    desktop-file-utils appstream \
    xorg-x11-server-Xvfb xorg-x11-xauth xwininfo xdpyinfo xdotool weston \
    python3 gnupg2 curl
