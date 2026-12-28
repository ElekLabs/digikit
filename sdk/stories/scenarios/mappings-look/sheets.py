"""PROTOTYPE (lane/mappings-look): the reference sheet and a click-through page from the story goldens of the mappings screens.

    sh sdk/stories/scenarios/mappings-look/run.sh

Writes out/mappings-look/reference.png and play.html. Only our own drawings.
"""

import base64
import io
import json
import re
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
GOLDEN = ROOT / "sdk/stories/golden/dt2"
OUT = ROOT / "out/mappings-look"
SCALE = 6
LIT, DARK, PAPER, INK, FAINT = (236, 240, 244), (0, 0, 0), (38, 40, 44), (240, 240, 240), (160, 164, 170)
STORY = re.compile(r'\{"((?:mappings|shortcuts)-[a-z0-9-]+)",\s*\w+,\s*0,\s*"([^"]*)",\s*DK_STORY_SCREEN[^}]*\}')
# the sections of the sheet, by the start of the story name
SECTIONS = [("List", "mappings-list"), ("One mapping", "mappings-one"), ("Learn", "mappings-learn"), ("Shortcut manager", "shortcuts-")]
W, H, PAD, COLS = 128 * SCALE, 64 * SCALE, 24, 3
CELL_H = H + 74


# stories that show what one device prints
DEVICE_OF = {"shortcuts-state-label-src": "dn2", "shortcuts-state-label-mod": "st"}


def screen(name):
    one = Image.open(GOLDEN.parent / DEVICE_OF.get(name, "dt2") / f"{name}.png").convert("L")
    rgb = Image.new("RGB", one.size, DARK)
    rgb.paste(LIT, mask=one.point(lambda v: 255 if v > 127 else 0))
    return rgb.resize((one.width * SCALE, one.height * SCALE), Image.NEAREST)


def font(size):
    return ImageFont.load_default(size=size)


def reference(stories):
    groups = [(title, [s for s in stories if s[0].startswith(prefix)]) for title, prefix in SECTIONS]
    height = PAD + sum(60 + (len(items) + COLS - 1) // COLS * CELL_H for _, items in groups)
    sheet = Image.new("RGB", (PAD + COLS * (W + PAD), height), PAPER)
    draw = ImageDraw.Draw(sheet)
    top = PAD
    for title, items in groups:
        draw.text((PAD, top), title, font=font(32), fill=INK)
        top += 60
        for n, (name, caption) in enumerate(items):
            x, y = PAD + (n % COLS) * (W + PAD), top + (n // COLS) * CELL_H
            draw.rectangle([x - 4, y - 4, x + W + 3, y + H + 3], fill=DARK)
            sheet.paste(screen(name), (x, y))
            draw.text((x, y + H + 12), caption, font=font(21), fill=FAINT)
        top += (len(items) + COLS - 1) // COLS * CELL_H
    sheet.save(OUT / "reference.png")


PAGE = """<!doctype html><meta charset="utf-8"><title>Mappings and shortcuts</title>
<style>body{background:#26282c;color:#eee;font:16px system-ui;margin:24px}img{image-rendering:pixelated;width:768px;border:6px solid #000;display:block}p{color:#aaa;max-width:780px}</style>
<img id="screen"><p id="caption"></p><p>Left/Right arrow or click the screen: step through. Space: play.</p>
<script>const D=__DATA__;let i=0,t=0;const $=id=>document.getElementById(id);
function show(){const s=D[i];$('screen').src=s[2];$('caption').textContent=(i+1)+'/'+D.length+'  '+s[0]+': '+s[1]}
const step=n=>{i=(i+n+D.length)%D.length;show()};$('screen').onclick=()=>step(1);
onkeydown=e=>{if(e.key==='ArrowRight')step(1);else if(e.key==='ArrowLeft')step(-1);else if(e.key===' '){e.preventDefault();if(t){clearInterval(t);t=0}else t=setInterval(()=>step(1),1400)}};show();</script>
"""


# the two screens side by side, state by state
PAIRS = [
    ("mappings-list", "shortcuts-list"),
    ("mappings-list-default", "shortcuts-list-changed"),
    ("mappings-list-filter", "shortcuts-list-filter"),
    ("mappings-list-only", "shortcuts-list-only"),
    ("mappings-list-long", "shortcuts-list-long"),
    ("mappings-list-clash", "shortcuts-press-replaces"),
    ("mappings-list-missing", "shortcuts-list-taken"),
    ("mappings-learn-menu", "shortcuts-menu"),
    ("mappings-learn-1", "shortcuts-press"),
    ("mappings-learn-actions", "shortcuts-press-save-for"),
    ("mappings-learn-full", "shortcuts-note-refused"),
    ("mappings-list-empty", "shortcuts-empty"),
]


def family(stories):
    captions = dict(stories)
    sheet = Image.new("RGB", (PAD + 2 * (W + PAD), 70 + len(PAIRS) * CELL_H + PAD), PAPER)
    draw = ImageDraw.Draw(sheet)
    for i, title in enumerate(("MIDI MAPPINGS", "SHORTCUT MANAGER")):
        draw.text((PAD + i * (W + PAD), 20), title, font=font(32), fill=INK)
    for row, pair in enumerate(PAIRS):
        for i, name in enumerate(pair):
            x, y = PAD + i * (W + PAD), 74 + row * CELL_H
            draw.rectangle([x - 4, y - 4, x + W + 3, y + H + 3], fill=DARK)
            sheet.paste(screen(name), (x, y))
            draw.text((x, y + H + 12), captions[name], font=font(21), fill=FAINT)
    sheet.save(OUT / "family.png")


def states(stories):
    items = [s for s in stories if s[0].startswith("shortcuts-state-")]
    sheet = Image.new("RGB", (PAD + COLS * (W + PAD), 70 + (len(items) + COLS - 1) // COLS * CELL_H + PAD), PAPER)
    draw = ImageDraw.Draw(sheet)
    draw.text((PAD, 20), "SHORTCUT MANAGER: other states", font=font(32), fill=INK)
    for n, (name, caption) in enumerate(items):
        x, y = PAD + (n % COLS) * (W + PAD), 74 + (n // COLS) * CELL_H
        draw.rectangle([x - 4, y - 4, x + W + 3, y + H + 3], fill=DARK)
        sheet.paste(screen(name), (x, y))
        draw.text((x, y + H + 12), caption, font=font(21), fill=FAINT)
    sheet.save(OUT / "shortcut-states.png")


def play_page(stories):
    shots = []
    for name, caption in stories:
        buffer = io.BytesIO()
        screen(name).save(buffer, "PNG")
        shots.append((name, caption, "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()))
    (OUT / "play.html").write_text(PAGE.replace("__DATA__", json.dumps(shots)))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    stories = [(m[1], m[2]) for f in ("mappings.c", "shortcuts.c") for m in STORY.finditer((ROOT / "sdk/stories/scenarios" / f).read_text())]
    reference(stories)
    family(stories)
    states(stories)
    play_page(stories)
    print(OUT / "reference.png", len(stories))


if __name__ == "__main__":
    main()
