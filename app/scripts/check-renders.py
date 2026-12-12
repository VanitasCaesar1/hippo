#!/usr/bin/env python3
"""Check what scripts/render.sh wrote: a real image and a sane element tree for each.

    python3 -I check-renders.py <output dir> <scale> <number of renders>

The checks are the ones that catch a blank or broken render without a person:
the PNG has the window's size at the scale, is not one flat colour, and the tree
has no Rune warnings and holds the top bar and the section tabs.
"""
import json
import struct
import sys
import zlib
from pathlib import Path

WINDOW = (1280, 760)
# Home's collapsed layout is rendered at the window's least size (880 by 600).
SMALL = (880, 600)
PARTS = (1440, 1000)


def png_size(data):
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    return struct.unpack(">II", data[16:24])


def distinct_colours(data):
    """The number of distinct values among a sample of the PNG's decoded bytes (the console look is
    greys, so the sample is large enough to reach the edges and the text)."""
    pos, idat = 8, b""
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos : pos + 8])
        if kind == b"IDAT":
            idat += data[pos + 8 : pos + 8 + n]
        pos += 12 + n
    raw = zlib.decompress(idat)
    return len(set(raw[:: max(1, len(raw) // 65536)]))


def keys(tree):
    out = []
    for el in tree.get("elements", []):
        if isinstance(el, dict) and el.get("key"):
            out.append(el["key"])
    return out


def main():
    out, scale, expected = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    problems = []
    pngs = sorted(out.glob("*.png"))
    if len(pngs) != expected:
        problems.append(f"expected {expected} renders, found {len(pngs)}")
    for png in pngs:
        data = png.read_bytes()
        size = png_size(data)
        want = SMALL if png.name.startswith("home-small") or "-small-" in png.name else PARTS if png.name.startswith("parts") else WINDOW
        if size != (want[0] * scale, want[1] * scale):
            problems.append(f"{png.name}: size {size}")
        if distinct_colours(data) < 8:
            problems.append(f"{png.name}: looks blank")
        tree = json.loads(png.with_suffix(".json").read_text())
        if tree.get("warnings"):
            problems.append(f"{png.name}: Rune warnings {tree['warnings']}")
        names = json.dumps(tree.get("accessibility", {}))
        # An open sheet is modal: the tree holds the sheet alone, behind it nothing is reachable.
        if png.name.startswith("welcome"):
            index = png.name.startswith(("welcome-counting", "welcome-ranked"))
            needs = ('"Setup steps"', '"Skip drafting"' if index else '"Skip setup"')
        elif png.name.startswith("search"):
            needs = ('"Search"',)
        elif png.name.startswith("home-checks"):
            needs = ('"Run checks"',)
        elif png.name.startswith("home-rules"):
            needs = ('"Done"',)
        elif png.name.startswith(("loadout-sheet", "sheet-zoom", "settings-instincts-sheet", "settings-instincts-undo")):
            # The chip sheets are modal too; Cancel is their first button.
            needs = ('"Cancel"',)
            if png.name.startswith("loadout-sheet-on"):
                needs += ('"Turn on chips"',)
        else:
            if "-zoom-out-small-" in png.name:
                needs = ('"Sections"', '"Search"', '"Repositories"')
                if png.name.startswith("settings"):
                    needs = ('"Search"',)
            elif "-small-" in png.name:
                needs = ('"Show sidebar"', '"Search"')
            else:
                needs = ('"Sections"', '"Search"', '"Repositories"')
            if png.name.startswith("loadout-empty-off"):
                needs += ('"Chips are off.', '"Turn on chips"')
            elif png.name.startswith("loadout-empty-on"):
                needs += ('"Make your first chip.', '"New chip"')
        for need in needs:
            if need not in names:
                problems.append(f"{png.name}: no {need} in the accessibility tree")
    for p in problems:
        print("FAIL", p)
    if problems:
        sys.exit(1)
    print(f"ok: {len(pngs)} renders checked")


main()
