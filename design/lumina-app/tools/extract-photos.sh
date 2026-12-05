#!/bin/bash
# Extracts the demo library's photographs from the app's own screenshots.
#
# The screenshots are the only source of real photos for this library, so
# each frame is cropped out of them. Two rules keep the crops honest:
#   - the baked-in rating badge is trimmed away (the prototype draws its
#     own marks), and
#   - `inset` trims a hairline of the neighbouring frame's edge off every
#     side, so no tile carries a stray border.
#
# grid.webp is the cleanest source: its month covers carry no overlays.
# hero.webp supplies the larger mosaic frames, video.webp the big pan.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
DESIGN="$(cd "$HERE/.." && pwd)"
ROOT="$(cd "$DESIGN/../.." && pwd)"
SHOTS="$ROOT/docs/assets/screenshots"
OUT="$DESIGN/assets/photos"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

for f in hero video grid; do
  sips -s format jpeg "$SHOTS/$f.webp" --out "$WORK/$f.jpg" >/dev/null
done

# crop <src> <out> <x> <y> <w> <h> [inset]
# `inset` trims a hairline of the neighbouring frame's edge off every
# side, so no tile carries a stray border.
crop() {
  local inset="${7:-0}"
  local x=$(( $3 + inset ))
  local y=$(( $4 + inset ))
  local w=$(( $5 - inset * 2 ))
  local h=$(( $6 - inset * 2 ))
  sips -c "$h" "$w" --cropOffset "$y" "$x" "$WORK/$1.jpg" --out "$OUT/$2" >/dev/null
}

# --- grid.webp: month covers, a clean 4x4 grid ----------------------------
crop grid snowstreet.jpg   574  128  494  308 5
crop grid street.jpg      1111  128  485  308 5
crop grid peak.jpg        1641  128  490  308 5
crop grid foxwinter.jpg   2174  128  486  308 5
crop grid goose.jpg        574  568  494  304 5
crop grid snowpeak.jpg    1111  568  485  304 5
crop grid snowcity.jpg    1641  568  490  304 5
crop grid horses.jpg      2174  568  486  304 5
crop grid lakeroad.jpg     574 1002  494  306 5
crop grid autumn.jpg      1111 1002  485  306 5
crop grid frontenac.jpg   1641 1002  490  306 5
crop grid cathedral.jpg   2174 1002  486  306 5
crop grid greenhills.jpg   574 1436  494  308 5
# The grid's Years/Months/Days pill overlaps the bottom of the last row's
# frames, so the two it touches are cropped to their clean side.
crop grid greece.jpg      1111 1436  219  308 5
crop grid santorini.jpg   1908 1436  223  308 5
crop grid cabins.jpg      2174 1436  486  308 5

# --- hero.webp: the larger mosaic frames ---------------------------------
crop hero beach.jpg        566  122  630  355 5
crop hero mountains.jpg   1206  122  290  355 5
crop hero fortress.jpg    1506  122  640  355 5
crop hero lighthouse.jpg   566  545  570  330 5
crop hero harbour.jpg     1151  545  605  330 5
crop hero ruins.jpg       1766  545  480  330 5
crop hero crowd.jpg       1061  945  585  330 5
crop hero castle.jpg      1659  953  579  314 5
# The selection action bar floats over hero's bottom-left; trim above it.
crop hero hawk.jpg        1701 1355  545  265 5

# --- video.webp: the large pan frame, used as the loupe's subject ----------
# video.webp is 2880x1800; the frame spans x 432..2440, y 127..1250.
crop video aegina.jpg      432  127 2008 1123 5

echo "extracted $(ls "$OUT" | wc -l | tr -d ' ') photographs"
