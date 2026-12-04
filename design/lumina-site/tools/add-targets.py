#!/usr/bin/env python3
"""Adds the missing data-dc-id targets to the site pages.

The element names here are the ones a reviewer would point at: the promises,
the facts, the photos. Keeping them in one script means a later edit to the
markup cannot silently drop a target.
"""
import re
import sys

EDITS = {
    "home-poster.html": [
        ('<span><i class="ic ic-check"></i>No account</span>',
         '<span data-dc-id="promise-no-account"><i class="ic ic-check"></i>No account</span>'),
        ('<span><i class="ic ic-check"></i>No telemetry</span>',
         '<span data-dc-id="promise-no-telemetry"><i class="ic ic-check"></i>No telemetry</span>'),
        ('<span><i class="ic ic-check"></i>No cloud</span>',
         '<span data-dc-id="promise-no-cloud"><i class="ic ic-check"></i>No cloud</span>'),
        ('<span><i class="ic ic-check"></i>Your files untouched</span>',
         '<span data-dc-id="promise-files-untouched"><i class="ic ic-check"></i>Your files untouched</span>'),
    ],
    "home-statement.html": [
        ('<div class="fact">\n            <div class="fact__n">0</div>\n            <div class="fact__k">accounts to make</div>',
         '<div class="fact" data-dc-id="fact-accounts">\n            <div class="fact__n">0</div>\n            <div class="fact__k">accounts to make</div>'),
        ('<div class="fact">\n            <div class="fact__n">0</div>\n            <div class="fact__k">telemetry sent</div>',
         '<div class="fact" data-dc-id="fact-telemetry">\n            <div class="fact__n">0</div>\n            <div class="fact__k">telemetry sent</div>'),
        ('<div class="fact">\n            <div class="fact__n">0</div>\n            <div class="fact__k">files changed</div>',
         '<div class="fact" data-dc-id="fact-files">\n            <div class="fact__n">0</div>\n            <div class="fact__k">files changed</div>'),
        ('<div class="statement__glow"></div>',
         '<div class="statement__glow" data-dc-id="glow"></div>'),
    ],
    "home-split.html": [
        ('<li><i class="ic ic-unplug"></i>',
         '<li data-dc-id="promise-no-account"><i class="ic ic-unplug"></i>'),
        ('<li><i class="ic ic-shield"></i>',
         '<li data-dc-id="promise-no-telemetry"><i class="ic ic-shield"></i>'),
        ('<li><i class="ic ic-database"></i>',
         '<li data-dc-id="promise-local"><i class="ic ic-database"></i>'),
        ('<li><i class="ic ic-drive"></i>',
         '<li data-dc-id="promise-files-untouched"><i class="ic ic-drive"></i>'),
    ],
    "privacy.html": [
        ('<div class="guarantee">\n        <i class="ic ic-unplug"></i>',
         '<div class="guarantee" data-dc-id="guarantee-no-account">\n        <i class="ic ic-unplug"></i>'),
        ('<div class="guarantee">\n        <i class="ic ic-shield"></i>',
         '<div class="guarantee" data-dc-id="guarantee-no-telemetry">\n        <i class="ic ic-shield"></i>'),
        ('<div class="guarantee">\n        <i class="ic ic-database"></i>',
         '<div class="guarantee" data-dc-id="guarantee-local">\n        <i class="ic ic-database"></i>'),
        ('<div class="guarantee">\n        <i class="ic ic-drive"></i>',
         '<div class="guarantee" data-dc-id="guarantee-files">\n        <i class="ic ic-drive"></i>'),
    ],
    "mobile.html": [
        ('<li><i class="ic ic-check"></i>No account to make</li>',
         '<li data-dc-id="promise-no-account"><i class="ic ic-check"></i>No account to make</li>'),
        ('<li><i class="ic ic-check"></i>No telemetry, ever</li>',
         '<li data-dc-id="promise-no-telemetry"><i class="ic ic-check"></i>No telemetry, ever</li>'),
        ('<li><i class="ic ic-check"></i>Your originals untouched</li>',
         '<li data-dc-id="promise-files-untouched"><i class="ic ic-check"></i>Your originals untouched</li>'),
    ],
}

for page, pairs in EDITS.items():
    text = open(page).read()
    for old, new in pairs:
        if old not in text:
            sys.exit(f"{page}: pattern not found: {old[:60]!r}")
        text = text.replace(old, new, 1)
    ids = re.findall(r'data-dc-id="([^"]+)"', text)
    dupes = {i for i in ids if ids.count(i) > 1}
    if dupes:
        sys.exit(f"{page}: duplicate ids {dupes}")
    open(page, "w").write(text)
    print(f"{page}: {len(ids)} comment targets")
