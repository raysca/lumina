#!/usr/bin/env sh
# Check a built site (the output of build.sh): every local file the page or
# its stylesheet refers to exists, the page loads nothing from other hosts,
# and the copy carries none of the words the site must not use (tool names,
# untrue claims, the pre-release-skipping /releases/latest link, an
# unreplaced version placeholder). Usage: sh site/check.sh _site
set -eu
out=${1:?usage: check.sh SITE_DIR}
page="$out/index.html"
css="$out/assets/style.css"
js="$out/assets/site.js"
fail=0
bad() { echo "FAIL: $*"; fail=1; }

# Local files named by src/href in the page, relative to the site root.
for ref in $(grep -oE '(src|href)="[^"#][^"]*"' "$page" | sed -E 's/^[a-z]+="//; s/"$//; s/[?#].*//'); do
  case $ref in http:* | https:* | mailto:*) continue ;; esac
  [ -e "$out/$ref" ] || bad "missing file referenced by index.html: $ref"
done
# Files named by url() in the stylesheet, relative to assets/.
for ref in $(grep -oE 'url\("?[^")]+' "$css" | sed -E 's/^url\("?//'); do
  case $ref in data:* | http:* | https:*) continue ;; esac
  [ -e "$out/assets/$ref" ] || bad "missing file referenced by style.css: $ref"
done

# Nothing loaded from another host. In the page, a full URL may only appear
# in a link (<a>) or in <meta> (Open Graph); any other tag with one (img,
# srcset, poster, script, link rel=stylesheet...) would make a request.
# ponytail: assumes one tag per line, which is how index.html is written.
grep -noE '<[a-zA-Z]+[^>]*https?://[^>]*>' "$page" | grep -vE '^[0-9]+:<(a|meta) ' |
  sed 's/^/FAIL: tag reaching another host: /' > "$out/.external" || true
[ -s "$out/.external" ] && { cat "$out/.external"; fail=1; }
rm -f "$out/.external"
# The stylesheet and script need no full URLs at all, and the script makes
# no requests of its own.
grep -qE 'https?://' "$css" && bad "style.css refers to another host"
grep -qE 'https?://|fetch\(|XMLHttpRequest|sendBeacon|WebSocket|EventSource' "$js" && bad "site.js makes or names a network request"

# Forbidden words (case-insensitive), and HLS as a whole word, in everything
# a visitor's browser receives.
for f in "$page" "$css" "$js"; do
  for word in gstreamer ffmpeg yt-dlp curl homebrew m3u8 source-available notarised notarized \
              releases/latest '{{VERSION}}' cookies analytics; do
    grep -qiF -- "$word" "$f" && bad "forbidden word in ${f#"$out"/}: $word"
  done
  grep -qw HLS "$f" && bad "forbidden word in ${f#"$out"/}: HLS"
done

[ $fail -eq 0 ] && echo "site check passed: $out"
exit $fail
