#!/usr/bin/env python3
"""Applies the review notes to the site pages.

  * the headline names photos *and* videos
  * the download button names the visitor's platform
  * "See the source" carries the GitHub mark
"""
import sys

HEADLINE_OLD = "Your photos, on your computer. Nowhere else."
HEADLINE_NEW = "Your photos and videos, on your computer. Nowhere else."
STATEMENT_OLD = "Your photos. Your computer. Nowhere else."
STATEMENT_NEW = "Your photos and videos. Your computer. Nowhere else."

EDITS = {
    "home-poster.html": [
        (HEADLINE_OLD, HEADLINE_NEW),
        ('<a class="btn btn-primary" href="#download" data-dc-id="btn-download">'
         '<i class="ic ic-download" style="--sz:17px"></i>Download</a>',
         '<a class="btn btn-primary" href="#download" data-download data-dc-id="btn-download">'
         '<i class="ic ic-download" style="--sz:17px"></i>'
         '<span data-download-label>Download for macOS</span></a>'),
        ('<a class="btn btn-ghost" href="#" data-dc-id="btn-source">See the source</a>',
         '<a class="btn btn-ghost" href="#" data-dc-id="btn-source">'
         '<i class="ic ic-github" style="--sz:16px"></i>See the source</a>'),
    ],
    "home-statement.html": [
        (STATEMENT_OLD, STATEMENT_NEW),
    ],
    "home-split.html": [
        (HEADLINE_OLD, HEADLINE_NEW),
        ('<a class="btn btn-primary" href="#download" data-dc-id="btn-download">'
         '<i class="ic ic-download" style="--sz:17px"></i>Download</a>',
         '<a class="btn btn-primary" href="#download" data-download data-dc-id="btn-download">'
         '<i class="ic ic-download" style="--sz:17px"></i>'
         '<span data-download-label>Download for macOS</span></a>'),
        ('<a class="btn btn-ghost" href="#" data-dc-id="btn-source">See the source</a>',
         '<a class="btn btn-ghost" href="#" data-dc-id="btn-source">'
         '<i class="ic ic-github" style="--sz:16px"></i>See the source</a>'),
    ],
    "download.html": [
        ('<a class="btn btn-primary btn--lg" href="#" data-dc-id="btn-download">'
         '<i class="ic ic-download" style="--sz:18px"></i>Download</a>',
         '<a class="btn btn-primary btn--lg" href="#" data-download data-dc-id="btn-download">'
         '<i class="ic ic-download" style="--sz:18px"></i>'
         '<span data-download-label>Download for macOS</span></a>'),
        ('<div class="platform" data-dc-id="platform-macos">',
         '<div class="platform" data-os="mac" data-dc-id="platform-macos">'),
        ('<div class="platform" data-dc-id="platform-linux">',
         '<div class="platform" data-os="linux" data-dc-id="platform-linux">'),
    ],
}

for page, pairs in EDITS.items():
    text = open(page).read()
    applied = 0
    for old, new in pairs:
        if new in text:
            continue  # already applied
        if old not in text:
            sys.exit(f"{page}: NOT FOUND -> {old[:70]!r}")
        text = text.replace(old, new, 1)
        applied += 1
    open(page, "w").write(text)
    print(f"{page}: {applied} edits")
