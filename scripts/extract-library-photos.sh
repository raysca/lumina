#!/usr/bin/env bash
# Extracts the demo library's photographs for the product page.
#
# The demo library only exists as pixels inside the app's own screenshots,
# so the page's pictures are cropped back out of them. Each frame is taken
# from the cleanest source available and trimmed so no baked-in rating
# badge, zoom pill or selection border survives.
#
# Regenerate with:
#   bash scripts/extract-library-photos.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
shots="$root/docs/assets/screenshots"
out="$root/docs/assets/library"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

mkdir -p "$out"

for f in hero video grid; do
  sips -s format jpeg "$shots/$f.webp" --out "$work/$f.jpg" >/dev/null
done

# crop <source> <name> <x> <y> <w> <h>
# The name is without its extension; the inset trims a hairline of the
# neighbouring frame's edge off every side, so no photo carries a stray
# border.
crop() {
  local inset=4
  local x=$(( $3 + inset ))
  local y=$(( $4 + inset ))
  local w=$(( $5 - inset * 2 ))
  local h=$(( $6 - inset * 2 ))
  sips -c "$h" "$w" --cropOffset "$y" "$x" "$work/$1.jpg" \
    --out "$out/$2.jpg" >/dev/null
}

# grid.webp holds the cleanest frames: its month covers carry no overlays.
crop grid snowstreet   574  128  494  308
crop grid street      1111  128  485  308
crop grid peak        1641  128  490  308
crop grid goose        574  568  494  304
crop grid snowpeak    1111  568  485  304
crop grid lakeroad     574 1002  494  306
crop grid autumn      1111 1002  485  306
crop grid frontenac   1641 1002  490  306

# hero.webp carries a little more of the library the page shows.
crop hero beach        566  122  630  355
crop hero mountains   1206  122  290  355
crop hero fortress    1506  122  640  355
crop hero lighthouse   566  545  570  330
crop hero harbour     1151  545  605  330
crop hero ruins       1766  545  480  330
crop hero crowd       1061  945  585  330
crop hero castle      1659  953  579  314
crop hero hawk        1701 1355  545  265
crop hero snowcity     574 1355  545  330
crop hero cabinets    1111 1355  555  330
crop hero greece      1701 1355  545  330

echo "Wrote $(ls "$out" | wc -l | tr -d ' ') photographs to docs/assets/library/"
