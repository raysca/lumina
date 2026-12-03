#!/usr/bin/env bash
# Renders the README's designed images from assets.html with headless Chrome.
# Output: docs/assets/readme/<id>[-dark].png (and hero.jpg). macOS only (Chrome + sips).
# ponytail: PNG/JPEG because neither ffmpeg nor sips here can write WebP; switch if cwebp is installed.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
src="$root/scripts/readme-assets/assets.html"
out="$root/docs/assets/readme"
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
mkdir -p "$out"

# shot <id> <width> <height> <theme> <file>
shot() {
  "$chrome" --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files \
    --force-device-scale-factor=2 --default-background-color=00000000 \
    --window-size="$2,$3" --virtual-time-budget=3000 \
    --screenshot="$5" "file://$src?a=$1&t=$4" >/dev/null 2>&1
  [ -s "$5" ] || { echo "render failed: $1" >&2; exit 1; }
}

# Hero is opaque and dark on both GitHub themes; store it as JPEG to keep it small.
shot hero 1200 600 dark "$out/hero.png"
sips -s format jpeg -s formatOptions 85 "$out/hero.png" --out "$out/hero.jpg" >/dev/null
rm "$out/hero.png"

for b in btn-mac btn-linux btn-site; do shot "$b" 280 56 dark "$out/$b.png"; done

themed() { # themed <id> <width> <height>
  shot "$1" "$2" "$3" light "$out/$1.png"
  shot "$1" "$2" "$3" dark "$out/$1-dark.png"
}
for h in h-private h-video h-download h-fast h-cull h-search h-files; do themed "$h" 1000 150; done
for c in card-private card-video card-download card-files; do themed "$c" 600 300; done
themed files 1000 360

# Icon tiles for the README's feature tables; names are files in resources/icons/.
for i in bookmark picture-in-picture-2 film repeat unplug shield-check git-compare-arrows \
         layout-dashboard search sparkles sliders-horizontal share-2 layers folder-sync; do
  shot "tile&i=$i" 56 56 dark "$out/icon-$i.png"
done

ls -lh "$out"
