#!/usr/bin/env bash
# Tests scripts/release_gates.sh and scripts/publish_policy.sh.
#
# The gate evaluator touches git and the GitHub CLI, so each case builds a
# throwaway git repository and a `gh` stub whose answers the case controls.
# This runs on Linux CI (task 12).
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/lumina-gates-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

FAILS=0
pass() { printf 'ok   %s\n' "$1"; }
fail() { printf 'FAIL %s\n     %s\n' "$1" "${2:-}" >&2; FAILS=$((FAILS + 1)); }

# A fixture repository at version 0.2.0 on main with an origin/main ref and a
# `gh` stub. The stub reads $GH_STUB_DIR to answer runs/releases:
#   runs.json     what `gh run list --commit` prints
#   release.json  what `gh release view <tag>` prints ("" means not found)
new_fixture() {
    local name="$1"
    local dir="$WORK/$name"
    mkdir -p "$dir/crates/lumina-core" "$dir/crates/lumina-ui-gpui" \
        "$dir/resources" "$dir/scripts/lib" "$dir/bin" "$dir/stub" "$dir/out"
    cp "$ROOT_DIR/scripts/lib/common.sh" "$dir/scripts/lib/"
    cp "$ROOT_DIR/scripts/version.sh" "$dir/scripts/"
    cp "$ROOT_DIR/scripts/release_gates.sh" "$dir/scripts/"
    cp "$ROOT_DIR/scripts/publish_policy.sh" "$dir/scripts/"
    cat > "$dir/crates/lumina-core/Cargo.toml" <<'EOF'
[package]
name = "lumina-core"
version = "0.2.0"
EOF
    cat > "$dir/crates/lumina-ui-gpui/Cargo.toml" <<'EOF'
[package]
name = "lumina-ui-gpui"
version = "0.2.0"
EOF
    cat > "$dir/resources/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleShortVersionString</key>
    <string>0.2.0</string>
    <key>CFBundleVersion</key>
    <string>0.2.0</string>
</dict>
</plist>
EOF
    mkdir -p "$dir/packaging/arch"
    echo 'pkgver=0.2.0' > "$dir/packaging/arch/PKGBUILD"
    cat > "$dir/Makefile" <<'EOF'
.PHONY: all
VERSION := 0.2.0
EOF
    # gh stub: run list prints out/runs.json; release view prints
    # out/release.json or exits 1; fetch/other are ignored.
    cat > "$dir/bin/gh" <<'EOF'
#!/bin/sh
case "$1 $2" in
  "run list") cat "$GH_STUB_DIR/runs.json" 2>/dev/null || echo '[]' ;;
  "release view") f="$GH_STUB_DIR/release.json"; if [ -s "$f" ]; then cat "$f"; else echo "release not found" >&2; exit 1; fi ;;
  *) echo "gh stub: unhandled $*" >&2; exit 1 ;;
esac
EOF
    chmod +x "$dir/bin/gh"
    echo '[]' > "$dir/stub/runs.json"
    : > "$dir/stub/release.json"
    ( cd "$dir" \
        && git init -q -b main \
        && git config user.email t@t && git config user.name t \
        && git add -A && git commit -qm init )
    # Set origin/main to the committed tree.
    ( cd "$dir" && git update-ref refs/remotes/origin/main HEAD )
    echo "$dir"
}

# Runs the gate evaluator in a fixture.
gates() {
    local dir="$1"; shift
    ( cd "$dir" && PATH="$dir/bin:$PATH" GH="$dir/bin/gh" GH_STUB_DIR="$dir/stub" \
        GITHUB_REPOSITORY=owner/repo \
        LUMINA_VERSION_ROOT="$dir" ./scripts/release_gates.sh "$@" )
}

set_runs() { printf '%s' "$1" > "$2/stub/runs.json"; }

# A qualifying ci.yml run: a completed push run on main. `gh run list` returns
# newest first, so cases prepend newer runs.
run() { printf '{"conclusion":"%s","status":"%s","event":"%s","headBranch":"%s","databaseId":%s,"createdAt":"%s","url":"https://ci/%s"}' \
    "$1" "${2:-completed}" "${3:-push}" "${4:-main}" "${5:-1}" "${6:-2026-01-01T00:00:00Z}" "${5:-1}"; }
set_release() { printf '%s' "$1" > "$2/stub/release.json"; }

# The tag that matches the fixture's version.
TAG=v0.2.0

# === happy path: green commit on main, no release, no tag yet ===
d="$(new_fixture happy)"
set_runs "[$(run success completed push main 1)]" "$d"
out="$d/out/gates.json"
if gates "$d" HEAD "$out" >/dev/null 2>&1; then
    pass "dry run passes every blocking gate"
else
    fail "dry run passes every blocking gate" "$(cat "$out" 2>/dev/null)"
fi
# A dry_run keeps on_main/ci_green but skips the tag-only gates.
if [[ "$(jq -r '.gates.on_main and .gates.ci_green' "$out")" == "true" \
    && "$(jq -r '.dry_run' "$out")" == "true" ]]; then
    pass "dry run keeps on_main and ci_green, and is marked dry_run"
else
    fail "dry run keeps on_main and ci_green, and is marked dry_run"
fi

# === ci_green: no run ===
d="$(new_fixture no_ci)"
set_runs '[]' "$d"
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then fail "ci_green fails without a run"; else pass "ci_green fails without a run"; fi
if grep -q "no ci.yml run" "$d/out/g.json"; then pass "ci_green message names the missing run"; else fail "ci_green message names the missing run"; fi

# === ci_green: a later failing push must not be masked by an earlier success ===
d="$(new_fixture masked_by_failure)"
set_runs "[$(run failure completed push main 11 2026-01-02T00:00:00Z),$(run success completed push main 10 2026-01-01T00:00:00Z)]" "$d"
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then
    fail "ci_green uses the latest push run, not any earlier success"
else
    pass "ci_green uses the latest push run, not any earlier success"
fi
if grep -q "an earlier success does not count" "$d/out/g.json"; then
    pass "the masked-failure message explains why"
else
    fail "the masked-failure message explains why" "$(cat "$d/out/g.json")"
fi

# === ci_green: a pull-request run is not a substitute for a main push ===
d="$(new_fixture pr_only)"
set_runs "[$(run success completed pull_request feature 20)]" "$d"
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then
    fail "ci_green rejects a pull-request run as a substitute"
else
    pass "ci_green rejects a pull-request run as a substitute"
fi
if grep -q "only pull-request runs" "$d/out/g.json"; then
    pass "the pull-request-only message explains why"
else
    fail "the pull-request-only message explains why" "$(cat "$d/out/g.json")"
fi

# === ci_green: an in-progress push run is not green yet ===
d="$(new_fixture in_progress)"
set_runs "[$(run '' in_progress push main 30)]" "$d"
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then
    fail "ci_green refuses a run still in progress"
else
    pass "ci_green refuses a run still in progress"
fi

# === ci_green: a green push run on a non-base branch does not count ===
d="$(new_fixture other_branch)"
set_runs "[$(run success completed push feature 40)]" "$d"
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then
    fail "ci_green rejects a push run on another branch"
else
    pass "ci_green rejects a push run on another branch"
fi

# === ci_green: failing run ===
d="$(new_fixture red_ci)"
set_runs "[$(run failure completed push main 2)]" "$d"
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then fail "ci_green fails on a red run"; else pass "ci_green fails on a red run"; fi

# === on_main: commit not on main ===
d="$(new_fixture off_main)"
set_runs "[$(run success completed push main 3)]" "$d"
( cd "$d" && git checkout -q -b feature && git commit -q --allow-empty -m work )
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then fail "on_main fails off main"; else pass "on_main fails off main"; fi
if grep -q "not an ancestor of main" "$d/out/g.json"; then pass "on_main message explains the failure"; else fail "on_main message explains the failure"; fi

# === version_match: files disagree ===
d="$(new_fixture mismatch)"
set_runs "[$(run success completed push main 4)]" "$d"
( cd "$d" && sed -i.bak 's/^VERSION := .*/VERSION := 9.9.9/' Makefile && git add -A && git commit -qm break )
if gates "$d" HEAD "$d/out/g.json" >/dev/null 2>&1; then fail "version_match fails when files disagree"; else pass "version_match fails when files disagree"; fi

# === tag path: a real tag that does not match the version ===
d="$(new_fixture wrong_tag)"
set_runs "[$(run success completed push main 5)]" "$d"
( cd "$d" && git tag -a v0.3.0 -m "wrong" )
if gates "$d" v0.3.0 "$d/out/g.json" >/dev/null 2>&1; then fail "version_match rejects a mismatched tag"; else pass "version_match rejects a mismatched tag"; fi
if grep -q "does not match version" "$d/out/g.json"; then pass "mismatched tag message is specific"; else fail "mismatched tag message is specific"; fi

# === tag path: prerelease suffix rejected ===
d="$(new_fixture suffix)"
set_runs "[$(run success completed push main 6)]" "$d"
( cd "$d" && git tag -a v0.2.0-rc.1 -m rc )
if gates "$d" v0.2.0-rc.1 "$d/out/g.json" >/dev/null 2>&1; then fail "tag_plain_semver rejects a suffix"; else pass "tag_plain_semver rejects a suffix"; fi

# === tag path: correct tag, no release -> passes; published -> fails ===
d="$(new_fixture tag_ok)"
set_runs "[$(run success completed push main 7)]" "$d"
( cd "$d" && git tag -a "$TAG" -m "Lumina $TAG" )
set_release '' "$d"
if gates "$d" "$TAG" "$d/out/g.json" >/dev/null 2>&1; then pass "a matching new tag passes"; else fail "a matching new tag passes" "$(cat "$d/out/g.json")"; fi
if [[ "$(jq -r '.dry_run' "$d/out/g.json")" == "false" ]]; then pass "a real tag is not a dry run"; else fail "a real tag is not a dry run"; fi

set_release '{"tagName":"v0.2.0","isDraft":false,"url":"https://x"}' "$d"
if gates "$d" "$TAG" "$d/out/g2.json" >/dev/null 2>&1; then fail "tag_is_new fails on a published release"; else pass "tag_is_new fails on a published release"; fi

set_release '{"tagName":"v0.2.0","isDraft":true,"url":"https://x"}' "$d"
if gates "$d" "$TAG" "$d/out/g3.json" >/dev/null 2>&1; then pass "tag_is_new allows an existing draft"; else fail "tag_is_new allows an existing draft"; fi
if [[ "$(jq -r '.existing_draft' "$d/out/g3.json")" == "true" ]]; then pass "an existing draft is recorded"; else fail "an existing draft is recorded"; fi

# === tag path: gh release view transient/auth error must block, not pass ===
cat > "$d/bin/gh" <<'EOF'
#!/bin/sh
case "$1 $2" in
  "run list") cat "$GH_STUB_DIR/runs.json" 2>/dev/null || echo '[]' ;;
  "release view") echo "HTTP 502: Bad Gateway" >&2; exit 1 ;;
  *) echo "gh stub: unhandled $*" >&2; exit 1 ;;
esac
EOF
chmod +x "$d/bin/gh"
if gates "$d" "$TAG" "$d/out/g4.json" >/dev/null 2>&1; then
    fail "tag_is_new must fail when gh release view errors"
else
    pass "tag_is_new must fail when gh release view errors"
fi
if grep -q "could not check existing release" "$d/out/g4.json"; then
    pass "gh release view error explains the block"
else
    fail "gh release view error explains the block" "$(cat "$d/out/g4.json")"
fi

# === publish policy ===
d="$(new_fixture policy)"
# Helper: write a gates file with the given booleans and print the verdict.
verdict() {
    local dir="$1" json="$2"
    printf '%s' "$json" > "$dir/out/policy.json"
    ( cd "$dir" && ./scripts/publish_policy.sh "$dir/out/policy.json" ) 2>/dev/null || true
}
core='"version_match":true,"tag_plain_semver":true,"on_main":true,"ci_green":true,"tag_is_new":true,"linux_signed":true,"manifest_signed":true'
all_true="{\"dry_run\":false,\"gates\":{$core,\"macos_signed\":true,\"macos_notarized\":true}}"
if [[ "$(verdict "$d" "$all_true")" == "publish" ]]; then pass "policy publishes a fully signed release"; else fail "policy publishes a fully signed release"; fi

adhoc="{\"dry_run\":false,\"gates\":{$core,\"macos_signed\":false,\"macos_notarized\":false}}"
if [[ "$(verdict "$d" "$adhoc")" == "publish" ]]; then pass "policy publishes an ad-hoc build that passes the core gates"; else fail "policy publishes an ad-hoc build that passes the core gates"; fi

signed_only="{\"dry_run\":false,\"gates\":{$core,\"macos_signed\":true,\"macos_notarized\":false}}"
if [[ "$(verdict "$d" "$signed_only")" == "publish" ]]; then pass "policy publishes a signed-only build that passes the core gates"; else fail "policy publishes a signed-only build that passes the core gates"; fi

absent="{\"dry_run\":false,\"gates\":{\"version_match\":true,\"tag_plain_semver\":true,\"on_main\":true,\"tag_is_new\":true,\"linux_signed\":true,\"manifest_signed\":true,\"macos_signed\":false,\"macos_notarized\":false}}"
if [[ "$(verdict "$d" "$absent")" == "draft" ]]; then pass "policy drafts when a core gate is absent"; else fail "policy drafts when a core gate is absent"; fi

adhoc_off_main="{\"dry_run\":false,\"gates\":{\"version_match\":true,\"tag_plain_semver\":true,\"on_main\":false,\"ci_green\":true,\"tag_is_new\":true,\"linux_signed\":true,\"manifest_signed\":true,\"macos_signed\":false,\"macos_notarized\":false}}"
if [[ "$(verdict "$d" "$adhoc_off_main")" == "draft" ]]; then pass "policy drafts an ad-hoc build with a failed core gate"; else fail "policy drafts an ad-hoc build with a failed core gate"; fi

no_manifest="{\"dry_run\":false,\"gates\":{\"version_match\":true,\"tag_plain_semver\":true,\"on_main\":true,\"ci_green\":true,\"tag_is_new\":true,\"linux_signed\":true,\"manifest_signed\":false,\"macos_signed\":true,\"macos_notarized\":true}}"
if [[ "$(verdict "$d" "$no_manifest")" == "draft" ]]; then pass "policy drafts without a manifest"; else fail "policy drafts without a manifest"; fi

no_linux="{\"dry_run\":false,\"gates\":{\"version_match\":true,\"tag_plain_semver\":true,\"on_main\":true,\"ci_green\":true,\"tag_is_new\":true,\"linux_signed\":false,\"manifest_signed\":true,\"macos_signed\":true,\"macos_notarized\":true}}"
if [[ "$(verdict "$d" "$no_linux")" == "draft" ]]; then pass "policy drafts without a signed Linux package"; else fail "policy drafts without a signed Linux package"; fi

dry_all="{\"dry_run\":true,\"gates\":{$core,\"macos_signed\":true,\"macos_notarized\":true}}"
if [[ "$(verdict "$d" "$dry_all")" == "draft" ]]; then pass "policy never publishes a dry run"; else fail "policy never publishes a dry run"; fi

if [[ $FAILS -ne 0 ]]; then
    echo "$FAILS release gate test(s) failed" >&2
    exit 1
fi
echo "all release gate tests passed"