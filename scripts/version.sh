#!/usr/bin/env bash
# The one place that reads and writes Lumina's version.
#
# The version lives in six files that must agree (RELEASING.md):
#   crates/lumina-core/Cargo.toml, crates/lumina-ui-gpui/Cargo.toml,
#   resources/Info.plist (CFBundleShortVersionString and CFBundleVersion),
#   Makefile VERSION, packaging/arch/PKGBUILD pkgver, and the derived Cargo.lock.
#
# Usage:
#   version.sh current                  print the version
#   version.sh check                    fail, listing every mismatch, if they disagree
#   version.sh next <major|minor|patch> print the next version
#   version.sh bump <major|minor|patch> rewrite every file, then Cargo.lock
#   version.sh tag <version>            create the annotated release tag
#
# Paths are relative to the repository root; LUMINA_VERSION_ROOT overrides it so
# the tests can run against fixtures.
set -euo pipefail

ROOT_DIR="${LUMINA_VERSION_ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
cd "$ROOT_DIR"
# shellcheck source=scripts/lib/common.sh
. "$ROOT_DIR/scripts/lib/common.sh"

PRIMARY="crates/lumina-ui-gpui/Cargo.toml"
CORE="crates/lumina-core/Cargo.toml"
PLIST="resources/Info.plist"
MAKEFILE="Makefile"
PKGBUILD="packaging/arch/PKGBUILD"

die() {
    echo "version: $*" >&2
    exit 1
}

# Prints `name=version` for every version-bearing file. A file with the key
# twice is reported twice so `check` shows both.
read_versions() {
    echo "crates/lumina-core/Cargo.toml=$(crate_version "$CORE")"
    echo "crates/lumina-ui-gpui/Cargo.toml=$(crate_version "$PRIMARY")"
    echo "resources/Info.plist CFBundleShortVersionString=$(plist_version "$PLIST")"
    echo "resources/Info.plist CFBundleVersion=$(plist_cfbundle_version "$PLIST")"
    echo "Makefile VERSION=$(sed -n 's/^VERSION := //p' "$MAKEFILE" | head -1)"
    echo "packaging/arch/PKGBUILD pkgver=$(sed -n 's/^pkgver=//p' "$PKGBUILD")"
}

# CFBundleVersion is the second plist key; plist_version in common.sh only
# reads the short version string.
plist_cfbundle_version() {
    if command -v /usr/libexec/PlistBuddy >/dev/null 2>&1; then
        /usr/libexec/PlistBuddy -c "Print :CFBundleVersion" "${1:-$PLIST}"
    else
        grep -A1 '<key>CFBundleVersion</key>' "${1:-$PLIST}" \
            | sed -n 's/.*<string>\(.*\)<\/string>.*/\1/p'
    fi
}

# The version every other file must match.
current() {
    crate_version "$PRIMARY"
}

# Exits 1 listing every file whose version is empty or differs from the
# primary one. Prints nothing when they agree.
check() {
    local expected
    expected="$(current)"
    local bad=0 line name value
    if [[ -z "$expected" ]]; then
        echo "version: crates/lumina-ui-gpui/Cargo.toml has no version" >&2
        return 1
    fi
    while IFS= read -r line; do
        name="${line%%=*}"
        value="${line#*=}"
        if [[ "$value" != "$expected" ]]; then
            echo "version: ${name} is '${value}', expected '${expected}'" >&2
            bad=1
        fi
    done < <(read_versions)
    return "$bad"
}

# Prints the next version for the bump part. Only plain major.minor.patch is
# supported: the in-app updater ignores anything else (docs/updates.md).
next() {
    local part="${1:?usage: version.sh next <major|minor|patch>}"
    local version major minor patch
    version="$(current)"
    if [[ ! "$version" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
        die "current version '$version' is not major.minor.patch"
    fi
    major="${BASH_REMATCH[1]}"
    minor="${BASH_REMATCH[2]}"
    patch="${BASH_REMATCH[3]}"
    case "$part" in
        major) major=$((major + 1)); minor=0; patch=0 ;;
        minor) minor=$((minor + 1)); patch=0 ;;
        patch) patch=$((patch + 1)) ;;
        *) die "unknown bump part '$part' (use major, minor or patch)" ;;
    esac
    echo "$major.$minor.$patch"
}

# Rewrites the version in a Cargo.toml dependency-free way (`^version = "..."`).
set_cargo_version() {
    local file="$1" new="$2"
    sed -i.bak -E "s/^version = \"[^\"]*\"/version = \"$new\"/" "$file"
    rm -f "$file.bak"
}

# Rewrites a plist string. PlistBuddy writes the file back and keeps its
# formatting; Linux has no PlistBuddy, so replace the `<string>` that follows
# the key there (the plist stores one string per key).
set_plist_version() {
    local key="$1" new="$2"
    if command -v /usr/libexec/PlistBuddy >/dev/null 2>&1; then
        /usr/libexec/PlistBuddy -c "Set :$key $new" "$PLIST"
        return
    fi
    # The value is on the line after the key.
    awk -v key="<key>$key</key>" -v new="$new" '
        { print }
        $0 ~ key { getline; sub(/<string>[^<]*<\/string>/, "<string>" new "</string>"); print; next }
    ' "$PLIST" > "$PLIST.new"
    mv "$PLIST.new" "$PLIST"
}

bump() {
    local part="${1:?usage: version.sh bump <major|minor|patch>}"
    local new old
    new="$(next "$part")"
    old="$(current)"
    if ! check >/dev/null 2>&1; then
        check >&2
        die "refusing to bump: the version files already disagree"
    fi
    if [[ -n "$(git status --porcelain 2>/dev/null)" && "${LUMINA_ALLOW_DIRTY:-0}" != "1" ]]; then
        die "working tree is not clean; commit or stash first (LUMINA_ALLOW_DIRTY=1 overrides)"
    fi
    echo "bumping $old -> $new"
    set_cargo_version "$CORE" "$new"
    set_cargo_version "$PRIMARY" "$new"
    set_plist_version CFBundleShortVersionString "$new"
    set_plist_version CFBundleVersion "$new"
    sed -i.bak -E "s/^VERSION := .*/VERSION := $new/" "$MAKEFILE"
    rm -f "$MAKEFILE.bak"
    # A new version starts again at package release 1.
    sed -i.bak -E -e "s/^pkgver=.*/pkgver=$new/" -e "s/^pkgrel=.*/pkgrel=1/" "$PKGBUILD"
    rm -f "$PKGBUILD.bak"
    # The workspace crates are path dependencies, so Cargo only re-records
    # their version here; `cargo check -q --workspace` needs no build.
    if ! cargo check -q --workspace 2>/dev/null; then
        cargo update -q --workspace
    fi
    check >/dev/null || { check >&2; die "the bumped tree still disagrees"; }
    echo "every version file is now $new"
}

# Creates the annotated release tag. Refuses unless the tree agrees and the tag
# does not exist, so a typo cannot produce a release that fails its own gate.
tag() {
    local version="${1:?usage: version.sh tag <version>}"
    local name="v$version"
    if ! check >/dev/null 2>&1; then
        check >&2
        die "refusing to tag: the version files disagree"
    fi
    if [[ "$(current)" != "$version" ]]; then
        die "tag $name does not match the current version $(current)"
    fi
    if git rev-parse -q --verify "refs/tags/$name" >/dev/null; then
        die "tag $name already exists"
    fi
    git tag -a "$name" -m "Lumina v$version"
    echo "created annotated tag $name on $(git rev-parse --short HEAD)"
    echo "push it with: git push origin $name"
}

main() {
    local cmd="${1:-}"
    [[ $# -gt 0 ]] && shift
    case "$cmd" in
        current) current ;;
        check) check ;;
        next) next "$@" ;;
        bump) bump "$@" ;;
        tag) tag "$@" ;;
        *)
            echo "usage: version.sh {current|check|next <part>|bump <part>|tag <version>}" >&2
            exit 2
            ;;
    esac
}

main "$@"