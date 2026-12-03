#!/usr/bin/env bash
# Installs the Arch Linux packages Lumina needs to build, test, and smoke-test.
# CI and local container runs both use this script.
set -euo pipefail

SUDO=""
if [[ "$(id -u)" -ne 0 ]]; then
    SUDO="sudo"
fi

$SUDO pacman -Syu --noconfirm --needed \
    base-devel pkgconf \
    libxkbcommon libxkbcommon-x11 wayland \
    libx11 libxcb xcb-util xcb-util-image xcb-util-keysyms xcb-util-renderutil \
    xcb-util-wm xcb-util-cursor libxi libxcursor \
    libxrandr libxinerama libxext libxrender \
    alsa-lib systemd-libs vulkan-headers vulkan-icd-loader mesa \
    fontconfig freetype2 gtk3 glib2 cairo pango gdk-pixbuf2 \
    gstreamer gst-plugins-base gst-plugins-good gst-libav ffmpeg \
    desktop-file-utils appstream \
    xorg-server-xvfb xorg-xauth xorg-xwininfo xdotool weston \
    python gnupg curl
