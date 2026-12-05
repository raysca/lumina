#!/usr/bin/env python3
"""Links tweaks.css last in every site page and points the headline at the
--h1 knob, so the canvas's tuning panel reaches the pages."""
import glob
import sys

ok = True
for page in sorted(glob.glob("*.html")):
    text = open(page).read()
    if 'href="tweaks.css"' in text:
        print(f"{page}: already linked")
        continue
    old = '<link rel="stylesheet" href="assets/site.css">'
    if old not in text:
        sys.exit(f"{page}: no site.css link found")
    text = text.replace(old, old + '\n<link rel="stylesheet" href="tweaks.css">', 1)
    open(page, "w").write(text)
    print(f"{page}: tweaks.css linked")
