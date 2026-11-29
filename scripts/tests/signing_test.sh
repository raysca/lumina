#!/usr/bin/env bash
# Tests scripts/record_gate.sh and the lane logic of
# scripts/verify_macos_release.sh.
#
# record_gate needs only jq. verify_macos_release is tested with stub
# codesign/spctl/xcrun on PATH, so the lane rules run on Linux CI without a Mac.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/lumina-signing-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

FAILS=0
pass() { printf 'ok   %s\n' "$1"; }
fail() { printf 'FAIL %s\n     %s\n' "$1" "${2:-}" >&2; FAILS=$((FAILS + 1)); }

# A minimal gates file shaped like release_gates.sh writes it.
new_gates() {
    local f="$WORK/$1.json"
    cat > "$f" <<'EOF'
{
  "version": "0.2.0",
  "tag": "v0.2.0",
  "commit": "abc",
  "dry_run": false,
  "gates": {
    "version_match": true, "tag_plain_semver": true, "on_main": true,
    "ci_green": true, "tag_is_new": true,
    "macos_signed": false, "macos_notarized": false,
    "linux_signed": false, "manifest_signed": false
  },
  "skipped": [],
  "failures": []
}
EOF
    echo "$f"
}

RECORD="$ROOT_DIR/scripts/record_gate.sh"

# === record_gate sets a true gate ===
g="$(new_gates rec_true)"
"$RECORD" "$g" macos_signed true >/dev/null
if [[ "$(jq -r '.gates.macos_signed' "$g")" == "true" ]]; then pass "record_gate sets a true gate"; else fail "record_gate sets a true gate"; fi
if [[ "$(jq -r '.skipped | length' "$g")" == "0" ]]; then pass "a true gate adds no skipped note"; else fail "a true gate adds no skipped note"; fi

# === record_gate sets a false gate and records the reason ===
g="$(new_gates rec_false)"
"$RECORD" "$g" linux_signed false "LINUX_SIGNING_KEY not set" >/dev/null
if [[ "$(jq -r '.gates.linux_signed' "$g")" == "false" ]]; then pass "record_gate sets a false gate"; else fail "record_gate sets a false gate"; fi
if jq -e '.skipped | index("linux_signed: LINUX_SIGNING_KEY not set")' "$g" >/dev/null; then
    pass "a false gate records its reason"
else
    fail "a false gate records its reason" "$(jq -r '.skipped' "$g")"
fi

# === record_gate is idempotent on the skipped list ===
"$RECORD" "$g" linux_signed false "LINUX_SIGNING_KEY not set" >/dev/null
if [[ "$(jq -r '.skipped | length' "$g")" == "1" ]]; then pass "recording the same reason twice adds it once"; else fail "recording the same reason twice adds it once"; fi

# === record_gate keeps the order reasons were added ===
g="$(new_gates rec_order)"
"$RECORD" "$g" manifest_signed false "second in time" >/dev/null
"$RECORD" "$g" linux_signed false "first in time" >/dev/null
# `first in time` sorts after `second in time` alphabetically, so a sorted list
# would put it last; insertion order must put it last by when it was added.
order="$(jq -r '.skipped | join("|")' "$g")"
if [[ "$order" == "manifest_signed: second in time|linux_signed: first in time" ]]; then
    pass "skipped reasons keep insertion order"
else
    fail "skipped reasons keep insertion order" "$order"
fi

# === record_gate rejects bad input ===
if "$RECORD" "$g" bogus_gate true >/dev/null 2>&1; then fail "record_gate rejects an unknown gate"; else pass "record_gate rejects an unknown gate"; fi
if "$RECORD" "$g" macos_signed maybe >/dev/null 2>&1; then fail "record_gate rejects a non-boolean"; else pass "record_gate rejects a non-boolean"; fi

# === verify_macos_release: stub tools ===
# `bin/` holds stub codesign/spctl/xcrun; STUB_* env vars decide their answers.
make_stubs() {
    local dir="$WORK/$1"
    mkdir -p "$dir/bin" "$dir/Lumina.app"
    cat > "$dir/bin/codesign" <<'EOF'
#!/bin/sh
case "$1" in
  -dv) echo "${STUB_CODESIGN_INFO:-Signature=adhoc}" ;;
  --verify) exit "${STUB_VERIFY:-0}" ;;
esac
EOF
    cat > "$dir/bin/spctl" <<'EOF'
#!/bin/sh
exit "${STUB_SPCTL:-1}"
EOF
    cat > "$dir/bin/xcrun" <<'EOF'
#!/bin/sh
exit "${STUB_STAPLER:-1}"
EOF
    chmod +x "$dir/bin/codesign" "$dir/bin/spctl" "$dir/bin/xcrun"
    echo "$dir"
}

# Runs verify_macos_release in a fixture; LUMINA_VERIFY_NOTARIZED and STUB_*
# come from the caller's environment.
verify() {
    local dir="$1" gates="$2"
    ( cd "$dir" && PATH="$dir/bin:$PATH" \
        "$ROOT_DIR/scripts/verify_macos_release.sh" "$gates" "$dir/Lumina.app" )
}

# Ad-hoc lane: seals, no notarization. Should record signed=false, notarized=false.
d="$(make_stubs adhoc)"
g="$(new_gates adhoc)"
if STUB_CODESIGN_INFO="Signature=adhoc" STUB_VERIFY=0 LUMINA_VERIFY_NOTARIZED=0 \
    verify "$d" "$g" >/dev/null 2>&1; then
    pass "ad-hoc lane verifies"
else
    fail "ad-hoc lane verifies"
fi
if [[ "$(jq -r '.gates.macos_signed' "$g")" == "false" \
    && "$(jq -r '.gates.macos_notarized' "$g")" == "false" ]]; then
    pass "ad-hoc lane records signed=false, notarized=false"
else
    fail "ad-hoc lane records signed=false, notarized=false"
fi

# A broken seal fails every lane.
d="$(make_stubs broken)"
g="$(new_gates broken)"
if STUB_VERIFY=1 STUB_CODESIGN_INFO="Signature=adhoc" \
    verify "$d" "$g" >/dev/null 2>&1; then
    fail "a broken seal fails verification"
else
    pass "a broken seal fails verification"
fi

IDER_INFO="Authority=Developer ID Application: X (TEAM)"

# Signed-only lane: Developer ID, not notarized.
d="$(make_stubs signedonly)"
g="$(new_gates signedonly)"
STUB_CODESIGN_INFO="$IDER_INFO" STUB_VERIFY=0 LUMINA_VERIFY_NOTARIZED=0 \
    verify "$d" "$g" >/dev/null 2>&1
if [[ "$(jq -r '.gates.macos_signed' "$g")" == "true" \
    && "$(jq -r '.gates.macos_notarized' "$g")" == "false" ]]; then
    pass "signed-only lane records signed=true, notarized=false"
else
    fail "signed-only lane records signed=true, notarized=false" "$(jq -r '.gates' "$g")"
fi

# Notarized lane, everything passes.
d="$(make_stubs notarized)"
g="$(new_gates notarized)"
if STUB_CODESIGN_INFO="$IDER_INFO" STUB_VERIFY=0 STUB_SPCTL=0 STUB_STAPLER=0 \
    LUMINA_VERIFY_NOTARIZED=1 verify "$d" "$g" >/dev/null 2>&1; then
    pass "notarized lane verifies when spctl and stapler pass"
else
    fail "notarized lane verifies when spctl and stapler pass"
fi
if [[ "$(jq -r '.gates.macos_signed and .gates.macos_notarized' "$g")" == "true" ]]; then
    pass "notarized lane records both gates true"
else
    fail "notarized lane records both gates true"
fi

# Notarized lane with spctl failing fails the script.
d="$(make_stubs spctl_fail)"
g="$(new_gates spctl_fail)"
if STUB_CODESIGN_INFO="$IDER_INFO" STUB_VERIFY=0 STUB_SPCTL=1 STUB_STAPLER=0 \
    LUMINA_VERIFY_NOTARIZED=1 verify "$d" "$g" >/dev/null 2>&1; then
    fail "notarized lane fails when spctl rejects"
else
    pass "notarized lane fails when spctl rejects"
fi

# Notarized lane with an ad-hoc app refuses before checking spctl.
d="$(make_stubs adhoc_notarized)"
g="$(new_gates adhoc_notarized)"
if STUB_CODESIGN_INFO="Signature=adhoc" STUB_VERIFY=0 STUB_SPCTL=0 STUB_STAPLER=0 \
    LUMINA_VERIFY_NOTARIZED=1 verify "$d" "$g" >/dev/null 2>&1; then
    fail "notarized lane refuses an ad-hoc app"
else
    pass "notarized lane refuses an ad-hoc app"
fi

# Missing app path fails clearly.
d="$(make_stubs missing)"
g="$(new_gates missing)"
if PATH="$d/bin:$PATH" "$ROOT_DIR/scripts/verify_macos_release.sh" "$g" "$d/nope.app" >/dev/null 2>&1; then
    fail "verify refuses a missing app"
else
    pass "verify refuses a missing app"
fi

if [[ $FAILS -ne 0 ]]; then
    echo "$FAILS signing test(s) failed" >&2
    exit 1
fi
echo "all signing tests passed"