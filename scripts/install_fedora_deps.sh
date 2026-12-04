#!/usr/bin/env bash
# Installs the Fedora packages Lumina needs to build, test, smoke-test,
# and package as an RPM. CI and local container runs both use this script.
set -euo pipefail

SUDO=""
if [[ "$(id -u)" -ne 0 ]]; then
    SUDO="sudo"
fi

# Stock Fedora has no H.264 decoder (ffmpeg-free omits it). The video tests
# and the smoke run decode an H.264 clip, so install Cisco's OpenH264
# GStreamer plugin from Fedora's own fedora-cisco-openh264 repository, plus
# plugins-bad-free for h264parse: openh264dec only takes byte-stream H.264,
# so without the parser an MP4's avc stream finds no decoder. The libav plugin
# (built on ffmpeg-free) decodes the MPEG-4 Part 2 clips the player tests make,
# like gstreamer1.0-libav on Ubuntu and gst-libav on Arch.
$SUDO dnf install -y --enablerepo=fedora-cisco-openh264 \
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
    gstreamer1-plugins-base gstreamer1-plugins-good gstreamer1-plugin-openh264 \
    gstreamer1-plugins-bad-free gstreamer1-plugin-libav ffmpeg-free \
    desktop-file-utils appstream \
    xorg-x11-server-Xvfb xorg-x11-xauth xwininfo xdpyinfo xdotool weston \
    python3 gnupg2 curl
