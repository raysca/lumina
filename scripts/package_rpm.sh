#!/usr/bin/env bash
# Build a native RPM package for Fedora/RHEL-compatible Linux systems.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
# shellcheck source=scripts/lib/common.sh
. "$ROOT_DIR/scripts/lib/common.sh"

RPM_ARCH="$(uname -m)"
case "$RPM_ARCH" in
    x86_64|aarch64) ;;
    *) echo "Unsupported RPM architecture: $RPM_ARCH" >&2; exit 1 ;;
esac

VERSION="$(crate_version crates/lumina-ui-gpui/Cargo.toml)"
CORE_VERSION="$(crate_version crates/lumina-core/Cargo.toml)"
MAKE_VERSION="$(sed -n 's/^VERSION := //p' Makefile | head -1)"
PLIST_VERSION="$(plist_version resources/Info.plist)"
if [[ -z "$VERSION" || "$VERSION" != "$CORE_VERSION" || "$VERSION" != "$MAKE_VERSION" \
    || "$VERSION" != "$PLIST_VERSION" ]]; then
    echo "Version mismatch: lumina-ui-gpui=$VERSION lumina-core=$CORE_VERSION Makefile=$MAKE_VERSION Info.plist=$PLIST_VERSION" >&2
    exit 1
fi

APP_ID="io.github.raysca.Lumina"
DESKTOP="resources/linux/${APP_ID}.desktop"
METAINFO="resources/linux/${APP_ID}.metainfo.xml"

for tool in desktop-file-validate appstreamcli rpmbuild; do
    command -v "$tool" >/dev/null || {
        echo "Missing $tool; install desktop-file-utils, appstream, and rpm-build" >&2
        exit 1
    }
done
desktop-file-validate "$DESKTOP"
appstreamcli validate --no-net "$METAINFO"

cargo build --release -p lumina-ui-gpui --bin Lumina

OUT_DIR="target/release/bundle/linux"
RPM_TOPDIR="$(mktemp -d "${TMPDIR:-/tmp}/lumina-rpm.XXXXXX")"
trap 'rm -rf "$RPM_TOPDIR"' EXIT
mkdir -p "$RPM_TOPDIR"/{BUILD,RPMS,SOURCES,SPECS,SRPMS} "$OUT_DIR"

# Stage payload in SOURCES so rpmbuild can package the prebuilt binary cleanly.
PAYLOAD="$RPM_TOPDIR/SOURCES/lumina-$VERSION"
install -Dm755 target/release/Lumina "$PAYLOAD/usr/bin/lumina"
install -Dm644 resources/app_icon.png \
    "$PAYLOAD/usr/share/icons/hicolor/512x512/apps/${APP_ID}.png"
install -Dm644 "$DESKTOP" "$PAYLOAD/usr/share/applications/${APP_ID}.desktop"
install -Dm644 "$METAINFO" "$PAYLOAD/usr/share/metainfo/${APP_ID}.metainfo.xml"
install -Dm644 LICENSE "$PAYLOAD/usr/share/licenses/lumina/LICENSE"
# About > MIT License / Acknowledgements open these (app/preferences.rs).
install -Dm644 LICENSE "$PAYLOAD/usr/share/lumina/LICENSE"
install -Dm644 THIRD_PARTY_NOTICES.md "$PAYLOAD/usr/share/lumina/THIRD_PARTY_NOTICES.md"
# The licence texts of the Rust crates built in (THIRD_PARTY_NOTICES.md).
python3 scripts/crate_licenses.py target/CRATE_LICENSES.txt
install -Dm644 target/CRATE_LICENSES.txt "$PAYLOAD/usr/share/lumina/CRATE_LICENSES.txt"
for license in resources/fonts/Inter-LICENSE.txt \
    resources/fonts/InterTight-OFL.txt resources/fonts/JetBrainsMono-OFL.txt \
    resources/icons/LICENSE; do
    install -Dm644 "$license" \
        "$PAYLOAD/usr/share/licenses/lumina/$(basename "$license")"
done

SPEC="$RPM_TOPDIR/SPECS/lumina.spec"
cat > "$SPEC" <<EOF
%global debug_package %{nil}

Name:           lumina
Version:        $VERSION
Release:        1
Summary:        Local-first photo and video manager
License:        MIT
URL:            https://github.com/raysca/lumina
Requires:       gstreamer1-plugins-base
Requires:       gstreamer1-plugins-good
Requires:       (ffmpeg-free or ffmpeg)
Requires:       curl
Recommends:     yt-dlp

%description
Lumina catalogs and manages local photos and videos.

%install
cp -a %{_sourcedir}/lumina-%{version}/* %{buildroot}/

%files
%{_bindir}/lumina
%{_datadir}/applications/${APP_ID}.desktop
%{_datadir}/metainfo/${APP_ID}.metainfo.xml
%{_datadir}/icons/hicolor/512x512/apps/${APP_ID}.png
%{_datadir}/licenses/lumina/
%{_datadir}/lumina/
EOF

rpmbuild -bb --define "_topdir $RPM_TOPDIR" --target "$RPM_ARCH" "$SPEC"

BUILT_RPM="$RPM_TOPDIR/RPMS/$RPM_ARCH/lumina-${VERSION}-1.${RPM_ARCH}.rpm"
[[ -f "$BUILT_RPM" ]] || { echo "Expected RPM not found: $BUILT_RPM" >&2; exit 1; }

TARGET_RPM="$OUT_DIR/lumina-${VERSION}-1.${RPM_ARCH}.rpm"
cp "$BUILT_RPM" "$TARGET_RPM"
(cd "$OUT_DIR" && sha256sum "lumina-${VERSION}-1.${RPM_ARCH}.rpm" > SHA256SUMS-rpm.txt)
echo "Package: $TARGET_RPM"
