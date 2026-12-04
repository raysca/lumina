#!/usr/bin/env bash
# Verifies the built RPM package: checksum, install, launch under X11
# (scripts/linux_package_smoke.sh), and removal without leftovers while the
# user's files and config stay. Needs root/sudo, dnf, and xvfb-run.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
OUT_DIR="target/release/bundle/linux"

SUDO=""
if [[ "$(id -u)" -ne 0 ]]; then
    SUDO="sudo"
fi

(cd "$OUT_DIR" && sha256sum --check SHA256SUMS-rpm.txt)

RPM="$OUT_DIR/$(awk '/\.rpm$/ {print $2; exit}' "$OUT_DIR/SHA256SUMS-rpm.txt")"
[[ -f "$RPM" ]] || { echo "No checksummed .rpm in $OUT_DIR" >&2; exit 1; }

$SUDO dnf install -y "$ROOT_DIR/$RPM"
command -v lumina >/dev/null || { echo "lumina is not on PATH after install" >&2; exit 1; }
command -v curl >/dev/null || { echo "the package did not install curl" >&2; exit 1; }

APP_ID="io.github.raysca.Lumina"
DESKTOP="/usr/share/applications/${APP_ID}.desktop"
METAINFO="/usr/share/metainfo/${APP_ID}.metainfo.xml"
ICON="/usr/share/icons/hicolor/512x512/apps/${APP_ID}.png"
for installed in "$DESKTOP" "$METAINFO" "$ICON" \
    /usr/share/lumina/LICENSE /usr/share/lumina/THIRD_PARTY_NOTICES.md \
    /usr/share/lumina/CRATE_LICENSES.txt; do
    [[ -e "$installed" ]] || { echo "Package did not install $installed" >&2; exit 1; }
done
desktop-file-validate "$DESKTOP"
appstreamcli validate --no-net "$METAINFO"

SMOKE_HOME="$(mktemp -d "${TMPDIR:-/tmp}/lumina-rpm-check.XXXXXX")"
trap 'rm -rf "$SMOKE_HOME"' EXIT
mkdir -p "$SMOKE_HOME/user-library"
printf 'keep this\n' > "$SMOKE_HOME/user-library/keep-after-remove.txt"
LUMINA_PACKAGE_SMOKE_HOME="$SMOKE_HOME" xvfb-run -a ./scripts/linux_package_smoke.sh

$SUDO dnf remove -y lumina
if command -v lumina >/dev/null; then
    echo "lumina is still on PATH after removal" >&2
    exit 1
fi
for leftover in "/usr/share/applications/${APP_ID}.desktop" \
    "/usr/share/icons/hicolor/512x512/apps/${APP_ID}.png" \
    "/usr/share/metainfo/${APP_ID}.metainfo.xml"; do
    if [[ -e "$leftover" ]]; then
        echo "Package removal left $leftover" >&2
        exit 1
    fi
done
test -f "$SMOKE_HOME/user-library/keep-after-remove.txt" \
    || { echo "Package removal touched the user's files" >&2; exit 1; }
test -f "$SMOKE_HOME/config/lumina/config.json" \
    || { echo "The user's config is missing after removal" >&2; exit 1; }
echo "PASS: RPM package installs, launches and removes cleanly"
