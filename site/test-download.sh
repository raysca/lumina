#!/usr/bin/env sh
# Check the platform-aware download button in a built site: render the page
# in headless Chrome as each kind of visitor and read the first download
# button's label and link. Phones and tablets (whose browsers say "Mac OS X"
# or "Linux"), Windows and visitors without JavaScript must get the plain
# "Download" button pointing at the releases page, never a .dmg or .deb.
# Usage: sh site/test-download.sh _site
set -eu
out=${1:?usage: test-download.sh SITE_DIR}
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(bash "$root/scripts/version.sh" current)
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
port=8771
releases="https://github.com/raysca/lumina/releases"
files="$releases/download/v$version"

python3 -m http.server "$port" -d "$out" >/dev/null 2>&1 &
server=$!
trap 'kill $server 2>/dev/null' EXIT
sleep 1

fail=0
# check NAME UA LABEL HREF MENU; MENU is whether the ▾ button is "shown" (any
# visitor with JavaScript) or "hidden". UA "none" reads the page as served,
# which is what a browser without JavaScript shows (new headless Chrome
# ignores --disable-javascript).
check() {
  name=$1 ua=$2 want_label=$3 want_href=$4 want_menu=$5
  if [ "$ua" = none ]; then dom() { cat "$out/index.html"; }
  else dom() { "$chrome" --headless=new --disable-gpu --user-agent="$ua" --dump-dom "http://127.0.0.1:$port/" 2>/dev/null; }
  fi
  got=$(dom |
    python3 -c '
import sys, html.parser
class P(html.parser.HTMLParser):
    def __init__(s):
        super().__init__(); s.href = s.label = s.more = None; s.in_label = False
    def handle_starttag(s, tag, a):
        a = dict(a)
        if s.href is None and "data-download" in a: s.href = a.get("href")
        if s.label is None and "data-download-label" in a: s.in_label = True; s.label = ""
        if s.more is None and "split-more" in (a.get("class") or ""): s.more = "hidden" if "hidden" in a else "shown"
    def handle_data(s, d):
        if s.in_label: s.label += d
    def handle_endtag(s, tag):
        s.in_label = False
p = P(); p.feed(sys.stdin.read()); print(f"{p.label}|{p.href}|{p.more}")')
  label=${got%%|*}; rest=${got#*|}; href=${rest%%|*}; more=${rest#*|}
  if [ "$label" = "$want_label" ] && [ "$href" = "$want_href" ]; then
    echo "ok   $name: \"$label\" -> $href (menu $more)"
  else
    echo "FAIL $name: got \"$label\" -> $href, want \"$want_label\" -> $want_href"; fail=1
  fi
  [ "$more" = "$want_menu" ] || { echo "FAIL $name: menu button $more, want $want_menu"; fail=1; }
}

mac="Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15"
check macOS "$mac" "Download for macOS" "$files/Lumina-v$version.dmg" shown
check Linux "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36" \
  "Download for Linux" "$files/Lumina-v$version-linux-amd64.deb" shown
check "Linux on ARM" "Mozilla/5.0 (X11; Linux aarch64) AppleWebKit/537.36" "Download" "$releases" shown
check iPhone "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15" "Download" "$releases" shown
check iPad "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15" "Download" "$releases" shown
check Android "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36" "Download" "$releases" shown
check Windows "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36" "Download" "$releases" shown
check no-JavaScript none "Download" "$releases" hidden

[ $fail -eq 0 ] && echo "download button checks passed"
exit $fail
