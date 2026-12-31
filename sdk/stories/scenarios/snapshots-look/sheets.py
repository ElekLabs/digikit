"""PROTOTYPE (lane/snapshots-look): one sheet for each device from the story goldens of SNAPSHOTS.

    sh sdk/stories/scenarios/snapshots-look/run.sh

Writes out/snapshots-look/{dt2,dn2,st}.png. Only our own drawings.
"""

import re
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
OUT = ROOT / "out/snapshots-look"
SCALE, PAD, COLS = 4, 24, 4
LIT, DARK, PAPER, INK, FAINT = (236, 240, 244), (0, 0, 0), (38, 40, 44), (240, 240, 240), (168, 172, 178)
STORY = re.compile(r'SN_STORY\(\s*"(snapshots-[a-z0-9-]+)",\s*\w+,\s*"([^"]*)"\)')
SECTIONS = [
    ("1. The page: two looks. A (recommended) and B", ("snapshots-a-", "snapshots-b-")),
    ("2. Empty", ("snapshots-empty-",)),
    ("3. One snapshot opened", ("snapshots-open",)),
    ("4. The menu", ("snapshots-menu",)),
    ("5. EDIT, and the note of a key press", ("snapshots-edit-", "snapshots-note-")),
    ("6. MORPH", ("snapshots-morph-",)),
    ("7. Refusals", ("snapshots-refuse-",)),
]
W, H = 128 * SCALE, 64 * SCALE
CELL_H = H + 50


def sheet(device, stories):
    shown = [s for s in stories if device == "st" or s[0] != "snapshots-refuse-analog"]
    groups = [(title, [s for s in shown if s[0].startswith(prefixes)]) for title, prefixes in SECTIONS]
    height = PAD + sum(46 + (len(items) + COLS - 1) // COLS * CELL_H for _, items in groups)
    image = Image.new("RGB", (PAD + COLS * (W + PAD), height), PAPER)
    draw = ImageDraw.Draw(image)
    top = PAD
    for title, items in groups:
        draw.text((PAD, top), f"{title}", font=ImageFont.load_default(size=26), fill=INK)
        top += 46
        for n, (name, caption) in enumerate(items):
            x, y = PAD + (n % COLS) * (W + PAD), top + (n // COLS) * CELL_H
            one = Image.open(ROOT / f"sdk/stories/golden/{device}/{name}.png").convert("L")
            rgb = Image.new("RGB", one.size, DARK)
            rgb.paste(LIT, mask=one.point(lambda v: 255 if v > 127 else 0))
            draw.rectangle([x - 4, y - 4, x + W + 3, y + H + 3], fill=DARK)
            image.paste(rgb.resize((W, H), Image.NEAREST), (x, y))
            draw.text((x, y + H + 10), caption, font=ImageFont.load_default(size=18), fill=FAINT)
        top += (len(items) + COLS - 1) // COLS * CELL_H
    image.save(OUT / f"{device}.png")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    stories = STORY.findall((ROOT / "sdk/stories/scenarios/snapshots.c").read_text())
    for device in ("dt2", "dn2", "st"):
        sheet(device, stories)
    print(OUT, len(stories))


if __name__ == "__main__":
    main()
