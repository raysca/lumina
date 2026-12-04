#!/usr/bin/env python3
"""Rebuilds a page's mosaic block: the hand-written tiles, then enough
repeated ones to reach the bottom of the stage.

The mosaic's tiles are one block of markup, and where that block ends has
to be found by nesting, not by the next "</div>" — a tile carries its own
<div class="tile__marks">, so the next closing tag is not the mosaic's.

    python3 tools/fill-mosaic.py <page.html> <count>
"""
import re
import sys

PAGE, COUNT = sys.argv[1], int(sys.argv[2])

PHOTOS = [
    ("beach", "Rows of beach umbrellas on a wide sand beach"),
    ("fortress", "Stone fortress above a harbour"),
    ("lighthouse", "Lighthouse on a breakwater above a harbour"),
    ("harbour", "Harbour town with a domed church at dusk"),
    ("ruins", "Ancient ruins under a bright moon"),
    ("frontenac", "Château Frontenac lit up at dusk"),
    ("crowd", "Crowd of people walking under cherry blossom"),
    ("snowstreet", "Snow falling on a street lined with bare trees"),
    ("street", "Yellow townhouses on a sloping street"),
    ("peak", "Snow peaks on a pale horizon"),
    ("foxwinter", "A red fox walking through snow"),
    ("goose", "A goose walking over grass"),
    ("snowpeak", "A skier on a snow ridge"),
    ("autumn", "A road through autumn forest"),
    ("cathedral", "A cathedral spire above a town at night"),
    ("horses", "A herd of horses on open ground"),
    ("lakeroad", "A path along a lake shore"),
    ("castle", "A castle with coloured lights at dusk"),
    ("hawk", "A hawk in flight over water"),
    ("greece", "A Greek cove and island in the Aegean"),
    ("santorini", "Boats moored in a Greek harbour"),
    ("cabins", "Red cabins on a rocky hillside"),
    ("greenhills", "Green hills under low cloud"),
    ("snowcity", "A town seen from a snowy hillside"),
    ("mountains", "Snowy mountain ridge above a dark valley"),
]

LABELS = [
    None, None, "label-orange", "label-green", "label-blue",
    "label-yellow", "label-red", "label-purple",
]


def stars(n):
    on = '<i class="ic ic-star-fill"></i>' * n
    off = '<i class="ic ic-star ic--off"></i>' * (5 - n)
    return on + off


def tile(index):
    name, alt = PHOTOS[index % len(PHOTOS)]
    rating = [5, 5, 4, 5, 3, 4, 5, 5, 2][index % 9]
    label = LABELS[index % len(LABELS)]
    flag = (
        f'\n            <span class="tile__flag" style="background:var(--{label})"></span>'
        if label
        else ""
    )
    return (
        f'\n          <figure class="tile" data-cols="1" data-dc-id="tile-{name}-{index}">'
        f'\n            <img src="assets/photos/{name}.jpg" alt="{alt}">'
        f'\n            <div class="tile__marks">{stars(rating)}</div>'
        f'{flag}'
        f'\n          </figure>'
    )


def mosaic_bounds(text):
    """The mosaic's own start and end, found by counting <div> nesting.

    A tile carries its own <div class="tile__marks">, so the next closing
    tag after a tile is not the mosaic's — only nesting finds it.
    """
    start = text.index('<div class="mosaic"')
    i = text.index(">", start) + 1
    depth = 1
    while depth:
        open_div = text.find("<div", i)
        close_div = text.find("</div>", i)
        if close_div == -1:
            raise SystemExit("unbalanced <div> in the mosaic")
        if open_div != -1 and open_div < close_div:
            depth += 1
            i = text.index(">", open_div) + 1
        else:
            depth -= 1
            i = close_div + len("</div>")
    return start, i


text = open(PAGE).read()
start, end = mosaic_bounds(text)
opening_end = text.index(">", start) + 1
opening = text[start:opening_end]
body = text[opening_end:end]

# The hand-written tiles: the ones whose id has no numeric suffix.
kept = []
cursor = 0
while True:
    at = body.find('<figure class="tile"', cursor)
    if at == -1:
        break
    close = body.index("</figure>", at) + len("</figure>")
    chunk = body[at:close]
    dc = re.search(r'data-dc-id="([^"]+)"', chunk)
    if dc and not re.search(r"-\d+$", dc.group(1)):
        kept.append(chunk)
    cursor = close

# Enough repeated tiles to reach the bottom of the stage.
taken = {re.search(r'data-dc-id="([^"]+)"', t).group(1) for t in kept}
index = 0
extra = []
while len(extra) < COUNT:
    name = PHOTOS[index % len(PHOTOS)][0]
    candidate = f"tile-{name}-{index}"
    if candidate not in taken:
        extra.append(tile(index))
        taken.add(candidate)
    index += 1

rebuilt = opening + "".join(kept) + "".join(extra) + "\n        </div>"
text = text[:start] + rebuilt + text[end:]
open(PAGE, "w").write(text)
print(f"{PAGE}: {len(kept)} hand-written + {len(extra)} repeated tiles")
