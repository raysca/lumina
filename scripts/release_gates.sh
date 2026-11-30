#!/usr/bin/env bash
# Evaluates the release gates for a tag and writes release-gates.json.
#
# This is the `preflight` job's logic, and it runs locally too. It answers one
# question: does this commit satisfy every gate that must hold before a build
# may become a release?
#
# Usage:
#   release_gates.sh <tag-or-sha> <output.json>
#
# Environment:
#   GITHUB_REPOSITORY   owner/repo (default: derived from `git remote`)
#   RELEASE_BASE_BRANCH branch a tag must be on (default: main)
#   GH                  gh binary to use (tests point this at a stub)
#
# Exit codes:
#   0  every blocking gate passes (signing gates are recorded, not decided here)
#   1  at least one blocking gate failed; the message names it and the evidence
#
# Blocking gates: version_match, tag_plain_semver, on_main, ci_green, tag_is_new.
# A dry run (a branch head, not a tag) skips tag-specific gates and records them
# as skipped. The signing gates (macos_signed, ...) are written as false and are
# filled in later by the jobs that know their result (record_gate.sh).
set -euo pipefail

ROOT_DIR="${LUMINA_VERSION_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
cd "$ROOT_DIR"

TARGET="${1:?usage: release_gates.sh <tag-or-sha> <output.json>}"
OUT="${2:?usage: release_gates.sh <tag-or-sha> <output.json>}"
GH="${GH:-gh}"
BASE_BRANCH="${RELEASE_BASE_BRANCH:-main}"
REPO="${GITHUB_REPOSITORY:-}"

if [[ -z "$REPO" ]]; then
    REPO="$(git config --get remote.origin.url 2>/dev/null \
        | sed -E 's#^(git@|https://)github\.com[:/]##; s#\.git$##')" || true
fi

# The commit the gates evaluate: a tag resolves to its commit, a branch to HEAD.
if git rev-parse -q --verify "refs/tags/$TARGET" >/dev/null; then
    IS_TAG=1
    COMMIT="$(git rev-list -n1 "$TARGET")"
else
    IS_TAG=0
    COMMIT="$(git rev-parse "$TARGET" 2>/dev/null \
        || git rev-parse HEAD)"
fi

failures=()
skipped=()

# Adds a blocking failure; the first one decides the message but every one is
# recorded so the summary shows all of them.
block() {
    failures+=("$1")
}

# Records a gate that a dry run cannot check.
note_skipped() {
    skipped+=("$1")
}

# === version_match ===
version_match=false
current_version=""
if current_version="$(./scripts/version.sh current 2>/dev/null)" \
    && ./scripts/version.sh check >/dev/null 2>&1; then
    version_match=true
else
    block "version_match: the version files disagree (run ./scripts/version.sh check)"
fi

# === tag_plain_semver ===
# A dry run evaluates a branch, so there is no tag to inspect: the tag is
# derived from the current version and must itself be plain semver.
tag_plain_semver=false
if [[ $IS_TAG -eq 1 ]]; then
    if [[ "$TARGET" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
        tag_plain_semver=true
    else
        block "tag_plain_semver: '$TARGET' is not vMAJOR.MINOR.PATCH (the updater ignores other tags)"
    fi
    # A tag must name the version it builds.
    if [[ "$version_match" == "true" ]] && [[ "v$current_version" != "$TARGET" ]]; then
        version_match=false
        block "version_match: tag $TARGET does not match version $current_version"
    fi
else
    tag_plain_semver=true
    note_skipped "tag_plain_semver: dry run (no tag)"
fi

# Fetch the base branch so ancestry is checked against the server's state, not a
# stale local ref. A local commit ahead of origin/main is not yet on main.
if git fetch -q origin "$BASE_BRANCH" 2>/dev/null; then
    base="origin/$BASE_BRANCH"
else
    base="refs/remotes/origin/$BASE_BRANCH"
fi
on_main=false
if git merge-base --is-ancestor "$COMMIT" "$base" 2>/dev/null; then
    on_main=true
elif ! git rev-parse -q --verify "$base" >/dev/null 2>&1; then
    block "on_main: cannot resolve $base (no origin/$BASE_BRANCH locally; fetch it)"
else
    block "on_main: $COMMIT is not an ancestor of $BASE_BRANCH (not merged, or from another branch)"
fi

# === ci_green ===
# The chosen policy: the latest ci.yml push run on the base branch for this
# commit must be green. Selecting the latest qualifying run means a later
# failing push cannot be masked by an earlier success, and a pull-request run
# (which is not the same check) is never a substitute.
ci_green=false
if [[ -z "$REPO" ]]; then
    block "ci_green: cannot determine owner/repo (set GITHUB_REPOSITORY)"
else
    runs="$("$GH" run list --repo "$REPO" --workflow=ci.yml --commit "$COMMIT" \
        --json conclusion,status,event,headBranch,createdAt,databaseId,url --limit 30 2>/dev/null || echo '[]')"
    # Qualifying runs: push events on the base branch. `gh run list` returns
    # newest first, so the first match is the latest.
    latest="$(printf '%s' "$runs" | jq -c --arg base "$BASE_BRANCH" '
        [ .[] | select(.event == "push" and .headBranch == $base) ]
        | first // empty' 2>/dev/null || true)"
    if [[ -z "$latest" ]]; then
        if [[ "$(printf '%s' "$runs" | jq -r 'length' 2>/dev/null || echo 0)" == "0" ]]; then
            block "ci_green: no ci.yml run for $COMMIT (push the commit to $BASE_BRANCH and let CI finish)"
        else
            block "ci_green: ci.yml for $COMMIT has no push run on $BASE_BRANCH (only pull-request runs, which do not count)"
        fi
    else
        conclusion="$(printf '%s' "$latest" | jq -r '.conclusion')"
        run_status="$(printf '%s' "$latest" | jq -r '.status')"
        url="$(printf '%s' "$latest" | jq -r '.url')"
        if [[ "$run_status" != "completed" ]]; then
            block "ci_green: the latest ci.yml push run for $COMMIT is still $run_status ($url)"
        elif [[ "$conclusion" == "success" ]]; then
            ci_green=true
        else
            block "ci_green: the latest ci.yml push run for $COMMIT is $conclusion ($url), an earlier success does not count"
        fi
    fi
fi

# === tag_is_new ===
# A published release must not be overwritten. An existing draft with the same
# tag is fine: the publish step reuses it after a failed attempt.
tag_is_new=false
existing_draft=false
if [[ $IS_TAG -eq 1 ]]; then
    err_file="$(mktemp "${TMPDIR:-/tmp}/lumina-gh-release-err.XXXXXX")"
    if release_json="$("$GH" release view "$TARGET" --repo "${REPO:-.}" \
        --json tagName,isDraft,url 2>"$err_file")"; then
        rm -f "$err_file"
        if [[ "$(printf '%s' "$release_json" | jq -r '.isDraft' 2>/dev/null)" == "true" ]]; then
            tag_is_new=true
            existing_draft=true
        else
            block "tag_is_new: $TARGET already has a published release"
        fi
    else
        err_msg="$(cat "$err_file" 2>/dev/null || true)"
        rm -f "$err_file"
        if printf '%s' "$err_msg" | grep -qi "release not found"; then
            tag_is_new=true
        else
            block "tag_is_new: could not check existing release for $TARGET ($err_msg)"
        fi
    fi
else
    tag_is_new=true
    note_skipped "tag_is_new: dry run (no tag)"
fi

# === signing gates ===
# Decided by the jobs that own them; written false here so publish has one
# shape to read.
macos_signed=false
macos_notarized=false
linux_signed=false
manifest_signed=false

# === write the result ===
# jq builds the object so quoting is never hand-rolled.
jq -n \
    --arg version "$current_version" \
    --arg tag "$([[ $IS_TAG -eq 1 ]] && echo "$TARGET" || echo "v$current_version")" \
    --arg commit "$COMMIT" \
    --arg repo "$REPO" \
    --arg base "$BASE_BRANCH" \
    --argjson dry_run "$([[ $IS_TAG -eq 1 ]] && echo false || echo true)" \
    --argjson existing_draft "$existing_draft" \
    --argjson version_match "$version_match" \
    --argjson tag_plain_semver "$tag_plain_semver" \
    --argjson on_main "$on_main" \
    --argjson ci_green "$ci_green" \
    --argjson tag_is_new "$tag_is_new" \
    --argjson macos_signed "$macos_signed" \
    --argjson macos_notarized "$macos_notarized" \
    --argjson linux_signed "$linux_signed" \
    --argjson manifest_signed "$manifest_signed" \
    --argjson skipped "$(printf '%s\n' "${skipped[@]:-}" | jq -R . | jq -s '[.[] | select(length > 0)]')" \
    --argjson failures "$(printf '%s\n' "${failures[@]:-}" | jq -R . | jq -s '[.[] | select(length > 0)]')" \
    '{
        version: $version,
        tag: $tag,
        commit: $commit,
        repo: $repo,
        base_branch: $base,
        dry_run: $dry_run,
        existing_draft: $existing_draft,
        gates: {
            version_match: $version_match,
            tag_plain_semver: $tag_plain_semver,
            on_main: $on_main,
            ci_green: $ci_green,
            tag_is_new: $tag_is_new,
            macos_signed: $macos_signed,
            macos_notarized: $macos_notarized,
            linux_signed: $linux_signed,
            manifest_signed: $manifest_signed
        },
        skipped: $skipped,
        failures: $failures
    }' > "$OUT"

echo "wrote $OUT"

if [[ ${#failures[@]} -gt 0 ]]; then
    echo "" >&2
    echo "release gates failed:" >&2
    for f in "${failures[@]}"; do
        echo "  - $f" >&2
    done
    exit 1
fi

echo "all blocking release gates passed"