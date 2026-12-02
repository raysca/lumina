#!/usr/bin/env sh
# Assemble the GitHub Pages site into _site/ (or the directory given as $1).
# Fonts and brand art are copied from resources/, app screenshots from
# docs/assets/screenshots/ and the demo library's photographs from
# docs/assets/library/ (shared with the README), so the site never drifts
# from the app and the repository does not carry two copies of them.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-"$root/_site"}
rm -rf "$out"
mkdir -p "$out/assets/fonts" "$out/assets/brand" "$out/assets/screenshots" \
         "$out/assets/icons" "$out/assets/library"
cp -R "$root/site/." "$out/"
rm -f "$out/build.sh"
cp "$root/resources/fonts/Inter-Regular.otf" "$root/resources/fonts/Inter-Medium.otf" \
   "$root/resources/fonts/Inter-SemiBold.otf" "$root/resources/fonts/Inter-LICENSE.txt" \
   "$root/resources/fonts/InterTight-SemiBold.ttf" "$root/resources/fonts/InterTight-OFL.txt" \
   "$root/resources/fonts/JetBrainsMono-Regular.ttf" "$root/resources/fonts/JetBrainsMono-OFL.txt" \
   "$out/assets/fonts/"
cp "$root/resources/brand/lumina-icon.svg" "$root/resources/brand/lumina-mark.svg" "$out/assets/brand/"
cp "$root"/docs/assets/screenshots/*.webp "$out/assets/screenshots/"
cp "$root"/docs/assets/library/*.jpg "$out/assets/library/"
# The page draws its Lucide glyphs as masks, so only the ones it uses are
# copied. Keep this list in step with the icon classes in assets/style.css.
for icon in check download unplug shield-check database hard-drive image \
             git-compare-arrows search video layers sparkles link info; do
  cp "$root/resources/icons/$icon.svg" "$out/assets/icons/$icon.svg"
done
echo "Site written to $out"
