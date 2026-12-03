#!/usr/bin/env bash
# Tests scripts/release_notes.sh: every downloadable file gets a direct link,
# sections appear only when they apply, and the notes never claim
# notarization or deny updates the build has.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
NOTES="$ROOT_DIR/scripts/release_notes.sh"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/lumina-notes-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

FAILS=0
pass() { printf 'ok   %s\n' "$1"; }
fail() { printf 'FAIL %s\n     %s\n' "$1" "${2:-}" >&2; FAILS=$((FAILS + 1)); }

BASE="https://github.com/raysca/lumina/releases/download/v0.3.0"
ALL_FILES=(Lumina-v0.3.0.dmg Lumina-v0.3.0-macos-universal.zip Lumina-v0.3.0-linux-amd64.deb
    SHA256SUMS.txt SHA256SUMS-linux.txt SHA256SUMS-linux.txt.asc lumina-linux-signing-key.asc
    update.json update.json.sig)

# notes_for NAME NOTARIZED FILE...: builds a release dir and gates file, prints the notes.
notes_for() {
    local name="$1" notarized="$2"
    shift 2
    local dir="$WORK/$name"
    mkdir -p "$dir/release"
    printf '{"version":"0.3.0","tag":"v0.3.0","commit":"abc1234","gates":{"macos_notarized":%s}}' \
        "$notarized" > "$dir/gates.json"
    local f
    for f in "$@"; do : > "$dir/release/$f"; done
    "$NOTES" "$dir/gates.json" "$dir/release"
}

# has NOTES TEXT / lacks NOTES TEXT: fixed-string checks.
has() { grep -qF -- "$2" <<<"$1"; }

all="$(notes_for all false "${ALL_FILES[@]}")"
missing=""
for f in Lumina-v0.3.0.dmg Lumina-v0.3.0-macos-universal.zip Lumina-v0.3.0-linux-amd64.deb \
    SHA256SUMS.txt SHA256SUMS-linux.txt SHA256SUMS-linux.txt.asc lumina-linux-signing-key.asc; do
    has "$all" "]($BASE/$f)" || missing="$missing $f"
done
if [[ -z "$missing" ]]; then pass "links every downloadable file"; else fail "links every downloadable file" "no link for:$missing"; fi
if has "$all" "update.json"; then fail "does not list the updater's manifest files"; else pass "does not list the updater's manifest files"; fi
if has "$all" "# Lumina v0.3.0" && has "$all" 'Commit: `abc1234`'; then
    pass "names the version and commit"
else
    fail "names the version and commit" "$all"
fi
if has "$all" "sudo apt install ./Lumina-v0.3.0-linux-amd64.deb"; then pass "Linux section shows the apt command"; else fail "Linux section shows the apt command"; fi

no_dmg="$(notes_for no_dmg false Lumina-v0.3.0-macos-universal.zip SHA256SUMS.txt)"
if ! has "$no_dmg" ".dmg)" && has "$no_dmg" "]($BASE/Lumina-v0.3.0-macos-universal.zip)"; then
    pass "omits the dmg line when there is no dmg"
else
    fail "omits the dmg line when there is no dmg" "$no_dmg"
fi

no_linux="$(notes_for no_linux false Lumina-v0.3.0.dmg Lumina-v0.3.0-macos-universal.zip SHA256SUMS.txt)"
if ! has "$no_linux" "## Linux" && ! has "$no_linux" "-linux-"; then
    pass "no Linux section without a Linux package"
else
    fail "no Linux section without a Linux package" "$no_linux"
fi

adhoc="$(notes_for adhoc false Lumina-v0.3.0.dmg Lumina-v0.3.0-macos-universal.zip)"
if has "$adhoc" "Open Anyway" && ! grep -qi 'is notarized' <<<"$adhoc" && ! grep -qi 'cannot install' <<<"$adhoc"; then
    pass "ad-hoc build gets the first-launch steps and no false claims"
else
    fail "ad-hoc build gets the first-launch steps and no false claims" "$adhoc"
fi

notarized="$(notes_for notarized true Lumina-v0.3.0.dmg Lumina-v0.3.0-macos-universal.zip)"
if ! has "$notarized" "Open Anyway"; then pass "notarized build gets no first-launch steps"; else fail "notarized build gets no first-launch steps"; fi

# Developer ID signed but not notarized: the updater requires notarization,
# so these installs update by hand and the notes must not promise otherwise.
mkdir -p "$WORK/signed_only/release"
: > "$WORK/signed_only/release/Lumina-v0.3.0.dmg"
printf '{"version":"0.3.0","tag":"v0.3.0","commit":"abc1234","gates":{"macos_signed":true,"macos_notarized":false}}' \
    > "$WORK/signed_only/gates.json"
signed_only="$("$NOTES" "$WORK/signed_only/gates.json" "$WORK/signed_only/release")"
if has "$signed_only" "Open Anyway" && ! has "$signed_only" "Check for Updates installs" && has "$signed_only" "install later releases by hand"; then
    pass "signed-only build: first-launch steps, updates by hand"
else
    fail "signed-only build: first-launch steps, updates by hand" "$signed_only"
fi

rc=0
"$NOTES" "$WORK/nope.json" "$WORK" >/dev/null 2>&1 || rc=$?
if [[ $rc -eq 2 ]]; then pass "refuses a missing gates file"; else fail "refuses a missing gates file" "exit $rc"; fi

if [[ $FAILS -ne 0 ]]; then
    echo "$FAILS release notes test(s) failed" >&2
    exit 1
fi
echo "all release notes tests passed"
