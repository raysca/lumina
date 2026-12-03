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

# Nothing loaded from another host.
grep -nE '<(img|script|link|source|iframe)[^>]+(src|href)="https?:' "$page" |
  grep -v 'rel="canonical"' | grep -v 'og:' |
  while read -r line; do echo "FAIL: external asset: $line"; done | grep . && fail=1

# Forbidden words (case-insensitive), and HLS as a whole word.
for word in gstreamer ffmpeg yt-dlp curl homebrew m3u8 source-available notarised notarized \
            releases/latest '{{VERSION}}' cookies analytics; do
  grep -qiF -- "$word" "$page" && bad "forbidden word in index.html: $word"
done
grep -qw HLS "$page" && bad "forbidden word in index.html: HLS"

[ $fail -eq 0 ] && echo "site check passed: $out"
exit $fail
