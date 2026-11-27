#!/usr/bin/env bash
# Verifies a packaged macOS release and records the result as gates.
#
# Runs the checks that decide whether a build is a normal, installable release,
# and writes macos_signed / macos_notarized into release-gates.json:
#   - codesign --verify --deep --strict : the code seal holds (always)
#   - spctl --assess                    : Gatekeeper accepts it (only when notarized)
#   - xcrun stapler validate            : the ticket is stapled (only when notarized)
#
# A failure in a check that applies to the current lane fails the script, so a
# signed but unnotarized build reported as notarized (or vice versa) cannot pass.
# The notarized lane is requested with LUMINA_VERIFY_NOTARIZED=1.
#
# Usage: verify_macos_release.sh <gates.json> [app-path]
set -euo pipefail

GATES="${1:?usage: verify_macos_release.sh <gates.json> [app-path]}"
APP="${2:-target/release/bundle/osx/Lumina.app}"
NOTARIZED="${LUMINA_VERIFY_NOTARIZED:-0}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RECORD="$ROOT_DIR/scripts/record_gate.sh"

[[ -d "$APP" ]] || { echo "verify_macos_release: no app at $APP" >&2; exit 1; }

# Is this a real Developer ID signature or an ad-hoc one?
if codesign -dv "$APP" 2>&1 | grep -q "Authority=Developer ID Application"; then
    signed=true
else
    signed=false
fi

# 1. The seal must verify in every lane, ad-hoc included.
if ! codesign --verify --deep --strict --verbose=2 "$APP"; then
    echo "verify_macos_release: the code seal does not verify" >&2
    exit 1
fi

if [[ "$NOTARIZED" == "1" ]]; then
    # A notarized release must be Developer ID signed.
    if [[ "$signed" != "true" ]]; then
        echo "verify_macos_release: notarized lane but the app is not Developer ID signed" >&2
        exit 1
    fi
    if ! spctl --assess --type execute --verbose=2 "$APP"; then
        echo "verify_macos_release: spctl rejected the app (not notarized?)" >&2
        exit 1
    fi
    if ! xcrun stapler validate "$APP"; then
        echo "verify_macos_release: the notarization ticket is not stapled" >&2
        exit 1
    fi
    "$RECORD" "$GATES" macos_signed true
    "$RECORD" "$GATES" macos_notarized true
else
    # spctl and stapler belong to the notarized lane; on a signed-only or
    # ad-hoc build they fail by design (RELEASING.md). Record the state instead
    # of running them.
    "$RECORD" "$GATES" macos_signed "$signed"
    "$RECORD" "$GATES" macos_notarized false "built without notarization"
    if [[ "$signed" == "true" ]]; then
        echo "verify_macos_release: Developer ID signed, not notarized" >&2
    else
        echo "verify_macos_release: ad-hoc signed" >&2
    fi
fi

echo "macOS release verification passed"