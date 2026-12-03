#!/usr/bin/env sh
# Regression test for check.sh: a clean build passes, and each way a page
# could reach another host (srcset, poster, a CSS @import, a script fetch)
# or carry a forbidden word in its stylesheet or script makes it fail.
# Usage: sh site/test-check.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
sh "$here/build.sh" "$tmp/site" >/dev/null
fail=0

sh "$here/check.sh" "$tmp/site" >/dev/null || { echo "FAIL clean build: check.sh rejected it"; fail=1; }

# probe NAME FILE SED-EXPRESSION: copy the site, apply the edit, expect a failure.
probe() {
  rm -rf "$tmp/p"; cp -R "$tmp/site" "$tmp/p"
  sed "$3" "$tmp/p/$2" > "$tmp/edit" && mv "$tmp/edit" "$tmp/p/$2"
  if sh "$here/check.sh" "$tmp/p" >/dev/null; then echo "FAIL $1: check.sh passed"; fail=1; else echo "ok   $1"; fi
}
probe "img srcset from another host" index.html 's|<img src="assets/screenshots/map.webp"|<img srcset="https://example.com/x.png 2x" src="assets/screenshots/map.webp"|'
probe "video poster from another host" index.html 's|</main>|<video poster="https://example.com/p.jpg"></video></main>|'
probe "stylesheet @import from another host" assets/style.css '1s|^|@import url("https://fonts.example.com/inter.css");|'
probe "stylesheet url() from another host" assets/style.css '1s|^|.x { background: url(https://example.com/a.png); }|'
probe "script fetch" assets/site.js '1s|^|fetch("/beacon");|'
probe "forbidden word in script" assets/site.js '1s|^|// uses ffmpeg|'
probe "forbidden word in stylesheet" assets/style.css '1s|^|/* HLS */|'

[ $fail -eq 0 ] && echo "check.sh regression tests passed"
exit $fail
