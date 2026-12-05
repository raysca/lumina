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
rm -f "$out/build.sh" "$out/check.sh" "$out/test-download.sh"
cp "$root/resources/fonts/Inter-Regular.otf" "$root/resources/fonts/Inter-Medium.otf" \
   "$root/resources/fonts/Inter-SemiBold.otf" "$root/resources/fonts/Inter-LICENSE.txt" \
   "$root/resources/fonts/InterTight-SemiBold.ttf" "$root/resources/fonts/InterTight-OFL.txt" \
   "$root/resources/fonts/JetBrainsMono-Regular.ttf" "$root/resources/fonts/JetBrainsMono-OFL.txt" \
   "$out/assets/fonts/"
cp "$root/resources/brand/lumina-icon.svg" "$root/resources/brand/lumina-mark.svg" "$out/assets/brand/"
cp "$root"/docs/assets/screenshots/*.webp "$root"/docs/assets/screenshots/*.jpg "$out/assets/screenshots/"
# Icon tiles and the sidecar diagram are shared with the README.
mkdir -p "$out/assets/readme"
cp "$root"/docs/assets/readme/hero.jpg "$out/assets/readme/"
cp "$root"/docs/assets/library/*.jpg "$out/assets/library/"
# The page draws its Lucide glyphs as masks, so only the ones it uses are
# copied. Keep this list in step with the icon classes in assets/style.css.
for icon in download chevron-down shield-check zap search film folder-open bookmark picture-in-picture-2 repeat git-compare-arrows layers sparkles sliders-horizontal; do
  cp "$root/resources/icons/$icon.svg" "$out/assets/icons/$icon.svg"
done
# Download links name the release files directly: GitHub's /releases/latest
# skips pre-releases, and every release so far is one. CI passes the newest
# published release in LUMINA_SITE_VERSION, so the links never point at a
# version that is bumped in the sources but not yet released; locally the
# source version is used.
version=${LUMINA_SITE_VERSION:-$(bash "$root/scripts/version.sh" current || true)}
if ! printf '%s\n' "$version" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$'; then
  echo "build.sh: no usable version (got '$version'); want MAJOR.MINOR.PATCH" >&2
  exit 1
fi
sed "s/{{VERSION}}/$version/g" "$out/index.html" > "$out/index.html.tmp"
mv "$out/index.html.tmp" "$out/index.html"
if grep -q '{{VERSION}}' "$out/index.html"; then
  echo "build.sh: {{VERSION}} left in index.html" >&2
  exit 1
fi
echo "Site written to $out (version $version)"
