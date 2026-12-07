#!/usr/bin/env bash
# Tests scripts/version.sh against throwaway fixtures, so the bump and tag
# rules that gate a release are checked on every platform (CI runs this on
# Linux, where PlistBuddy does not exist).
#
# Each case builds a minimal, self-consistent repository in a temp dir, points
# version.sh at it with LUMINA_VERSION_ROOT, and asserts the output or exit code.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/lumina-version-test.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

FAILS=0
pass() { printf 'ok   %s\n' "$1"; }
fail() { printf 'FAIL %s\n     %s\n' "$1" "${2:-}" >&2; FAILS=$((FAILS + 1)); }

# A fixture: the six version files, the shared helpers, version.sh, and a
# stub cargo (the fixture is not a workspace). Initialises a git repo so the
# dirty-tree and tag cases behave as in the real repository.
new_fixture() {
    local dir="$WORK/$1"
    mkdir -p "$dir/crates/lumina-core" "$dir/crates/lumina-ui-gpui" \
        "$dir/resources" "$dir/scripts/lib" "$dir/bin" "$dir/packaging/arch"
    cp "$ROOT_DIR/scripts/lib/common.sh" "$dir/scripts/lib/"
    cp "$ROOT_DIR/scripts/version.sh" "$dir/scripts/"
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
    cat > "$dir/Makefile" <<'EOF'
.PHONY: all
VERSION := 0.2.0
EOF
    printf 'pkgname=lumina\npkgver=0.2.0\npkgrel=2\n' > "$dir/packaging/arch/PKGBUILD"
    printf '#!/bin/sh\nexit 0\n' > "$dir/bin/cargo"
    chmod +x "$dir/bin/cargo"
    # A repo-local identity: `version.sh tag` makes an annotated tag, which
    # needs a tagger, and CI runners have no global git identity to fall
    # back on.
    ( cd "$dir" && git init -q && git config user.email t@t && git config user.name t \
        && git add -A && git commit -qm init )
    echo "$dir"
}

# Runs version.sh inside a fixture with the stub cargo first on PATH.
v() {
    local dir="$1"; shift
    ( cd "$dir" && PATH="$dir/bin:$PATH" LUMINA_VERSION_ROOT="$dir" ./scripts/version.sh "$@" )
}

# A helper plist value reader that does not need PlistBuddy.
plist_get() {
    local key="$1" file="$2"
    grep -A1 "<key>$key</key>" "$file" \
        | sed -n 's/.*<string>\(.*\)<\/string>.*/\1/p'
}

# === current / check agree ===
d="$(new_fixture agree)"
if [[ "$(v "$d" current)" == "0.2.0" ]]; then pass "current prints the version"; else fail "current prints the version"; fi
if v "$d" check >/dev/null 2>&1; then pass "check accepts an in-sync tree"; else fail "check accepts an in-sync tree"; fi

# === check reports every mismatch, not just the first ===
d="$(new_fixture mismatch)"
sed -i.bak 's/^version = "0.2.0"/version = "0.3.0"/' "$d/crates/lumina-core/Cargo.toml"
sed -i.bak 's/^VERSION := .*/VERSION := 9.9.9/' "$d/Makefile"
out="$(v "$d" check 2>&1)" && rc=0 || rc=$?
if [[ $rc -ne 0 ]]; then pass "check fails on a mismatch"; else fail "check fails on a mismatch"; fi
# Both the override Cargo file and the Makefile must be named.
if grep -q "lumina-core/Cargo.toml" <<<"$out" && grep -q "Makefile" <<<"$out"; then
    pass "check lists every disagreeing file"
else
    fail "check lists every disagreeing file" "$out"
fi
# An out-of-sync tree must not be tagged.
if v "$d" tag 0.2.0 >/dev/null 2>&1; then fail "tag refuses a disagreeing tree"; else pass "tag refuses a disagreeing tree"; fi

# === next !==
d="$(new_fixture next)"
for spec in "major:1.0.0" "minor:0.3.0" "patch:0.2.1"; do
    part="${spec%%:*}" want="${spec##*:}"
    got="$(v "$d" next "$part")"
    if [[ "$got" == "$want" ]]; then pass "next $part -> $want"; else fail "next $part" "got $got"; fi
done
# An unexpected part is rejected rather than guessed.
if v "$d" next huge >/dev/null 2>&1; then fail "next rejects an unknown part"; else pass "next rejects an unknown part"; fi

# === bump rewrites every source ===
d="$(new_fixture bump)"
if v "$d" bump patch >/dev/null; then pass "bump patch runs"; else fail "bump patch runs"; fi
for file in "crates/lumina-core/Cargo.toml" "crates/lumina-ui-gpui/Cargo.toml"; do
    if grep -q '^version = "0.2.1"' "$d/$file"; then pass "bump updated $file"; else fail "bump updated $file"; fi
done
if [[ "$(plist_get CFBundleShortVersionString "$d/resources/Info.plist")" == "0.2.1" \
    && "$(plist_get CFBundleVersion "$d/resources/Info.plist")" == "0.2.1" ]]; then
    pass "bump updated both plist keys"
else
    fail "bump updated both plist keys"
fi
if grep -q '^VERSION := 0.2.1' "$d/Makefile"; then pass "bump updated Makefile"; else fail "bump updated Makefile"; fi
if [[ "$(cat "$d/packaging/arch/PKGBUILD")" == $'pkgname=lumina\npkgver=0.2.1\npkgrel=1' ]]; then
    pass "bump updated PKGBUILD"
else
    fail "bump updated PKGBUILD"
fi
# The result must pass the gate it feeds.
if v "$d" check >/dev/null 2>&1; then pass "bumped tree passes check"; else fail "bumped tree passes check"; fi
# No stray backup files left behind.
if compgen -G "$d/**/*.bak" >/dev/null || compgen -G "$d/*.bak" >/dev/null; then
    fail "bump leaves no .bak files"
else
    pass "bump leaves no .bak files"
fi

# === bump refuses a dirty tree ===
d="$(new_fixture dirty)"
printf 'stray\n' >> "$d/Makefile"
if v "$d" bump patch >/dev/null 2>&1; then fail "bump refuses a dirty tree"; else pass "bump refuses a dirty tree"; fi
# ...unless explicitly overridden, which the maintainer uses knowingly.
if ( cd "$d" && PATH="$d/bin:$PATH" LUMINA_VERSION_ROOT="$d" LUMINA_ALLOW_DIRTY=1 ./scripts/version.sh bump patch >/dev/null ); then
    pass "bump honours LUMINA_ALLOW_DIRTY=1"
else
    fail "bump honours LUMINA_ALLOW_DIRTY=1"
fi

# === bump refuses when the tree already disagrees ===
d="$(new_fixture predirty)"
sed -i.bak 's/^VERSION := .*/VERSION := 9.9.9/' "$d/Makefile"
( cd "$d" && git -c user.email=t@t -c user.name=t commit --allow-empty -qm touch >/dev/null )
if v "$d" bump patch >/dev/null 2>&1; then fail "bump refuses a disagreeing tree"; else pass "bump refuses a disagreeing tree"; fi

# === tag ===
d="$(new_fixture tag)"
if v "$d" tag 0.2.0 >/dev/null; then pass "tag creates the release tag"; else fail "tag creates the release tag"; fi
msg="$(cd "$d" && git tag -l -n1 v0.2.0)"
if grep -q "Lumina v0.2.0" <<<"$msg"; then pass "tag is annotated with the version"; else fail "tag is annotated with the version"; fi
if v "$d" tag 0.2.0 >/dev/null 2>&1; then fail "tag refuses an existing tag"; else pass "tag refuses an existing tag"; fi
if v "$d" tag 0.3.0 >/dev/null 2>&1; then fail "tag refuses a non-current version"; else pass "tag refuses a non-current version"; fi

# === last line to the caller ===
if [[ $FAILS -ne 0 ]]; then
    echo "$FAILS version test(s) failed" >&2
    exit 1
fi
echo "all version tests passed"