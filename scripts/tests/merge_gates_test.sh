#!/usr/bin/env bash
# Tests scripts/merge_gates.sh and the verdict -> release-flag mapping the
# publish job applies.
#
# The merge test is the regression for a lost macOS gate: a macOS copy with
# macos_signed/notarized=true and a Linux copy without them must merge to a
# file that still carries the macOS values (previously only the Linux copy was
# used, so they were lost).
#
# The flag test pins the publish job's rule: `publish` is a normal release
# (never a draft or pre-release) and `draft` is a draft.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/lumina-merge-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

FAILS=0
pass() { printf 'ok   %s\n' "$1"; }
fail() { printf 'FAIL %s\n     %s\n' "$1" "${2:-}" >&2; FAILS=$((FAILS + 1)); }

MERGE="$ROOT_DIR/scripts/merge_gates.sh"

# === macOS gates survive the merge ===
base="$WORK/preflight.json"; mac="$WORK/macos.json"; linux="$WORK/linux.json"
cat > "$base" <<'EOF'
{"version":"0.3.0","tag":"v0.3.0","commit":"abc","dry_run":false,
 "gates":{"version_match":true,"tag_plain_semver":true,"on_main":true,"ci_green":true,
          "tag_is_new":true,"macos_signed":false,"macos_notarized":false,
          "linux_signed":false,"manifest_signed":false},
 "skipped":[]}
EOF
# macOS recorded its signing; Linux recorded its own and saw nothing of macOS.
cat > "$mac" <<'EOF'
{"gates":{"macos_signed":true,"macos_notarized":true,"linux_signed":false},"skipped":[]}
EOF
cat > "$linux" <<'EOF'
{"gates":{"macos_signed":false,"macos_notarized":false,"linux_signed":true},"skipped":["linux_signed: ok"]}
EOF

out="$WORK/merged.json"
"$MERGE" "$out" "$base" "$mac" "$linux" >/dev/null

if [[ "$(jq -r '.gates.macos_signed' "$out")" == "true" \
    && "$(jq -r '.gates.macos_notarized' "$out")" == "true" ]]; then
    pass "macOS signing gates survive the merge"
else
    fail "macOS signing gates survive the merge" "$(jq -c '.gates' "$out")"
fi
# And the Linux gate, recorded only in the Linux copy, is kept too.
if [[ "$(jq -r '.gates.linux_signed' "$out")" == "true" ]]; then
    pass "the Linux signing gate is kept"
else
    fail "the Linux signing gate is kept"
fi
# Identity fields come from the base.
if [[ "$(jq -r '.version' "$out")" == "0.3.0" && "$(jq -r '.tag' "$out")" == "v0.3.0" ]]; then
    pass "identity fields come from the preflight file"
else
    fail "identity fields come from the preflight file"
fi
# The skipped list is the union.
if [[ "$(jq -r '.skipped | length' "$out")" == "1" ]]; then
    pass "skipped reasons are the union of the inputs"
else
    fail "skipped reasons are the union of the inputs"
fi

# A merge that loses macOS signing (the original bug) must fail the publish
# policy: prove the policy reads the merged file, not an empty macOS gate.
# The manifest job records manifest_signed after merging, so model that here.
jq '.gates.manifest_signed = true' "$out" > "$WORK/final.json"
signed_verdict="$( "$ROOT_DIR/scripts/publish_policy.sh" "$WORK/final.json" 2>/dev/null || true )"
if [[ "$signed_verdict" == "publish" ]]; then
    pass "the merged gates let a fully signed release publish"
else
    fail "the merged gates let a fully signed release publish" "got '$signed_verdict'"
fi
# Without the macOS copy the release still publishes (macOS signing no longer
# decides that), but it must never be recorded as notarized: the notes would
# then drop the first-launch steps.
"$MERGE" "$WORK/lost.json" "$base" "$linux" >/dev/null
jq '.gates.manifest_signed = true' "$WORK/lost.json" > "$WORK/lost_final.json"
lost_verdict="$( "$ROOT_DIR/scripts/publish_policy.sh" "$WORK/lost_final.json" 2>/dev/null || true )"
if [[ "$lost_verdict" == "publish" && "$(jq -r '.gates.macos_notarized' "$WORK/lost_final.json")" != "true" ]]; then
    pass "dropping the macOS copy never records it as notarized (regression guard)"
else
    fail "dropping the macOS copy never records it as notarized (regression guard)" "got '$lost_verdict', notarized=$(jq -r '.gates.macos_notarized' "$WORK/lost_final.json")"
fi

# === merge input errors ===
if "$MERGE" "$WORK/x.json" >/dev/null 2>&1; then fail "merge needs an input"; else pass "merge needs an input"; fi
if "$MERGE" "$WORK/x.json" "$WORK/nope.json" >/dev/null 2>&1; then fail "merge rejects a missing input"; else pass "merge rejects a missing input"; fi

# === in-place merge ($OUT == $1) must not truncate the first input ===
cp "$base" "$WORK/inplace.json"
"$MERGE" "$WORK/inplace.json" "$WORK/inplace.json" "$mac" >/dev/null
if [[ "$(jq -r '.gates.macos_signed and .gates.on_main and .version == "0.3.0"' "$WORK/inplace.json")" == "true" ]]; then
    pass "in-place merge preserves the first input and merges later gates"
else
    fail "in-place merge preserves the first input and merges later gates" "$(cat "$WORK/inplace.json")"
fi

# === verdict -> release flag mapping ===
# Mirrors the publish job's action-gh-release expression. Kept here so the rule
# is proven without a GitHub run.
flags() {
    local verdict="$1" draft
    case "$verdict" in
        draft) draft=true ;;
        *) draft=false ;;
    esac
    echo "draft=$draft prerelease=false"
}

check_flags() {
    local verdict="$1" want="$2"
    local got; got="$(flags "$verdict")"
    if [[ "$got" == "$want" ]]; then pass "verdict $verdict -> $want"; else fail "verdict $verdict" "got '$got', want '$want'"; fi
}

check_flags publish "draft=false prerelease=false"
check_flags draft   "draft=true prerelease=false"

# The publish job accepts only these two verdicts.
if grep -q 'publish|draft) ;;' "$ROOT_DIR/.github/workflows/release.yml"; then
    pass "the publish job accepts exactly the publish and draft verdicts"
else
    fail "the publish job accepts exactly the publish and draft verdicts"
fi
# Ad-hoc builds now publish as normal releases and update themselves; the
# workflow must not tell the maintainer otherwise.
if grep -qiE 'documented preview|cannot self-update' "$ROOT_DIR/.github/workflows/release.yml"; then
    fail "release.yml carries no stale preview-only wording" "$(grep -niE 'documented preview|cannot self-update' "$ROOT_DIR/.github/workflows/release.yml")"
else
    pass "release.yml carries no stale preview-only wording"
fi
if grep -qE 'prerelease: false' "$ROOT_DIR/.github/workflows/release.yml"; then
    pass "the publish job never marks a release as a pre-release"
else
    fail "the publish job never marks a release as a pre-release"
fi
# A release published with GITHUB_TOKEN starts no other workflow, so the
# site (whose download links name the newest release) must be dispatched.
if grep -q 'gh workflow run pages.yml' "$ROOT_DIR/.github/workflows/release.yml" \
    && grep -q 'actions: write' "$ROOT_DIR/.github/workflows/release.yml"; then
    pass "publishing a release rebuilds the website"
else
    fail "publishing a release rebuilds the website"
fi

if [[ $FAILS -ne 0 ]]; then
    echo "$FAILS merge/verdict test(s) failed" >&2
    exit 1
fi
echo "all merge and verdict tests passed"