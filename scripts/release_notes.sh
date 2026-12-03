#!/usr/bin/env bash
# Writes a release's notes (Markdown) to stdout: a direct download link for
# every file people install or verify, the macOS first-launch steps while the
# build is not notarized, and the Linux install and verify steps when a .deb
# is attached. update.json(.sig) are attached for the updater but not listed.
#
# Usage: release_notes.sh <release-gates.json> <release-dir>
set -euo pipefail

GATES_JSON="${1:-}"
RELEASE_DIR="${2:-}"
if [[ -z "$GATES_JSON" || -z "$RELEASE_DIR" ]]; then
    echo "usage: release_notes.sh <release-gates.json> <release-dir>" >&2
    exit 2
fi
[[ -f "$GATES_JSON" ]] || { echo "release_notes: no file at $GATES_JSON" >&2; exit 2; }
[[ -d "$RELEASE_DIR" ]] || { echo "release_notes: no directory at $RELEASE_DIR" >&2; exit 2; }
command -v jq >/dev/null || { echo "release_notes: jq is required" >&2; exit 2; }

version="$(jq -r '.version' "$GATES_JSON")"
tag="$(jq -r '.tag' "$GATES_JSON")"
commit="$(jq -r '.commit' "$GATES_JSON")"
notarized="$(jq -r '.gates.macos_notarized' "$GATES_JSON")"
signed="$(jq -r '.gates.macos_signed' "$GATES_JSON")"
base="https://github.com/raysca/lumina/releases/download/$tag"

# Label for a known file name; empty for anything else.
label_for() {
    case "$1" in
        *.dmg) echo "macOS 12+ (Apple silicon and Intel): disk image" ;;
        *-macos-universal.zip) echo "macOS app as a zip (what in-app updates install)" ;;
        *-linux-amd64.deb) echo "Linux x86_64 (Ubuntu 24.04+): .deb package" ;;
        SHA256SUMS.txt) echo "macOS checksums" ;;
        SHA256SUMS-linux.txt) echo "Linux checksums" ;;
        SHA256SUMS-linux.txt.asc) echo "Linux checksums signature" ;;
        lumina-linux-signing-key.asc) echo "Linux signing key" ;;
        *) echo "" ;;
    esac
}

files=()
while IFS= read -r f; do files+=("$f"); done < <(ls "$RELEASE_DIR")

echo "# Lumina v$version"
echo ""
echo "## Download"
echo ""
deb=""
# Known files first, in this order; anything unrecognised after them.
for pattern in '*.dmg' '*-macos-universal.zip' '*-linux-amd64.deb' SHA256SUMS.txt \
    SHA256SUMS-linux.txt SHA256SUMS-linux.txt.asc lumina-linux-signing-key.asc; do
    for f in "${files[@]}"; do
        # shellcheck disable=SC2254 # $pattern is a glob on purpose
        case "$f" in $pattern)
            echo "- [$(label_for "$f")]($base/$f)"
            [[ "$f" == *.deb ]] && deb="$f"
            ;;
        esac
    done
done
for f in "${files[@]}"; do
    case "$f" in update.json | update.json.sig) continue ;; esac
    [[ -n "$(label_for "$f")" ]] && continue
    echo "- [$f]($base/$f)"
done
echo ""

if [[ "$notarized" != "true" ]]; then
    echo "## First launch on macOS"
    echo ""
    echo "This build is not notarized by Apple yet, so macOS asks you to approve it the first"
    echo "time: open **System Settings › Privacy & Security**, click **Open Anyway**, and confirm"
    echo "(on macOS 12–14: Control-click Lumina › **Open**)."
    echo ""
    if [[ "$signed" == "true" ]]; then
        # A Developer ID build's updater also requires notarization.
        echo "This build is Developer ID signed but not notarized, so Check for Updates cannot"
        echo "install a later release for it: install later releases by hand."
    else
        echo "Check for Updates installs later releases after verifying them against Lumina's"
        echo "signed update manifest."
    fi
    echo ""
fi

if [[ -n "$deb" ]]; then
    echo "## Linux"
    echo ""
    echo "Install with \`sudo apt install ./$deb\`. Verify the download first:"
    echo ""
    echo '```sh'
    echo "gpg --import lumina-linux-signing-key.asc"
    echo "gpg --verify SHA256SUMS-linux.txt.asc SHA256SUMS-linux.txt"
    echo "sha256sum --check SHA256SUMS-linux.txt"
    echo '```'
    echo ""
    echo "Updates on Linux are manual: Check for Updates tells you when a new version is out."
    echo ""
fi

echo "Commit: \`$commit\`"
