"""PROTOTYPE (lane/mappings-look): contact sheets and a click-through page from the story goldens of the three mappings concepts.

    uv run python sdk/stories/scenarios/mappings-look/sheets.py      (after `node packages/dkstories/cli/stories.mjs update`)

Writes out/mappings-look/{a,b,c,d}-sheet.png, overview.png and play.html. Only our own drawings.
"""

import base64
import io
import re
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
GOLDEN = ROOT / "sdk/stories/golden/dt2"
OUT = ROOT / "out/mappings-look"
SCALE = 6
LIT, DARK, PAPER, INK, FAINT = (236, 240, 244), (0, 0, 0), (38, 40, 44), (240, 240, 240), (160, 164, 170)
NAMES = {
    "d": "D  THE MIX: calm (D1) and calmer (D2), side by side",
    "a": "A  BROWSER: a grouped list, the selected row opens up",
    "b": "B  KNOB WALL: the knobs themselves, one page per track",
    "c": "C  PATCH BAY: every mapping is a cable from a source to a knob",
}
STORY = re.compile(r'\{"(mappings-([abcd])\d+-[a-z0-9-]+)",\s*\w+,\s*0,\s*"([^"]*)",\s*DK_STORY_SCREEN\}')


def stories():
    found = {}
    for key in NAMES:
        source = ROOT / f"sdk/stories/scenarios/mappings_{key}.c"
        if source.exists():
            found[key] = [(m[1], m[3]) for m in STORY.finditer(source.read_text())]
    return found


def screen(name):
    one = Image.open(GOLDEN / f"{name}.png").convert("L")
    rgb = Image.new("RGB", one.size, DARK)
    rgb.paste(LIT, mask=one.point(lambda v: 255 if v > 127 else 0))
    return rgb.resize((one.width * SCALE, one.height * SCALE), Image.NEAREST)


def font(size):
    return ImageFont.load_default(size=size)


W, H, PAD = 128 * SCALE, 64 * SCALE, 24


def wrap(draw, text, face, width):
    lines, line = [], ""
    for word in text.split():
        trial = f"{line} {word}".strip()
        if draw.textlength(trial, font=face) > width and line:
            lines.append(line)
            line = word
        else:
            line = trial
    return lines + [line]


def card(sheet, draw, x, y, name, caption):
    draw.rectangle([x - 4, y - 4, x + W + 3, y + H + 3], fill=DARK)
    sheet.paste(screen(name), (x, y))
    for i, line in enumerate(wrap(draw, caption, font(20), W)[:2]):
        draw.text((x, y + H + 10 + i * 25), line, font=font(20), fill=FAINT)


CELL_H = H + 74


def sheet_of(key, items):
    cols = 2
    rows = (len(items) + 1) // cols
    sheet = Image.new("RGB", (PAD + cols * (W + PAD), 70 + rows * CELL_H + PAD), PAPER)
    draw = ImageDraw.Draw(sheet)
    draw.text((PAD, 20), NAMES[key], font=font(30), fill=INK)
    for n, (name, caption) in enumerate(items):
        card(sheet, draw, PAD + (n % cols) * (W + PAD), 74 + (n // cols) * CELL_H, name, caption)
    sheet.save(OUT / f"{key}-sheet.png")


# the five screens side by side: the rows are told by the story names' kind
ROWS = [("List", "list"), ("One mapping", "one"), ("Learn 1", "learn-1"), ("Learn 2", "learn-2"), ("Learn 3", "learn-3"), ("Empty", "empty"), ("Clash", "clash")]


def overview(all_stories):
    keys = list(all_stories)
    label_w = 220
    sheet = Image.new("RGB", (label_w + len(keys) * (W + PAD), 80 + len(ROWS) * CELL_H + PAD), PAPER)
    draw = ImageDraw.Draw(sheet)
    for i, key in enumerate(keys):
        for j, line in enumerate(wrap(draw, NAMES[key], font(24), W)[:2]):
            draw.text((label_w + i * (W + PAD), 12 + j * 28), line, font=font(24), fill=INK)
    for r, (title, kind) in enumerate(ROWS):
        y = 84 + r * CELL_H
        draw.text((PAD, y + H // 2 - 14), title, font=font(26), fill=INK)
        for i, key in enumerate(keys):
            match = [s for s in all_stories[key] if re.fullmatch(rf"mappings-{key}\d+-{kind}", s[0])]
            if match:
                card(sheet, draw, label_w + i * (W + PAD), y, *match[0])
    sheet.save(OUT / "overview.png")


PAGE = """<!doctype html><meta charset="utf-8"><title>Mappings concepts</title>
<style>body{background:#26282c;color:#eee;font:16px system-ui;margin:24px}img{image-rendering:pixelated;width:768px;border:6px solid #000;display:block}
button{font:inherit;margin:0 6px 12px 0;padding:6px 14px}button.on{background:#fff}p{color:#aaa;max-width:780px}</style>
<div id="tabs"></div><img id="screen"><p id="caption"></p><p>Left/Right arrow or click the screen: step through. Space: play. 1 to 4: direction.</p>
<script>const D=__DATA__;let k='d',i=0,t=0;const $=id=>document.getElementById(id);
function show(){const s=D[k].stories[i];$('screen').src=s[2];$('caption').textContent=(i+1)+'/'+D[k].stories.length+'  '+s[1];
$('tabs').replaceChildren(...Object.keys(D).map(x=>{const b=document.createElement('button');b.textContent=D[x].name;b.className=x===k?'on':'';b.onclick=()=>{k=x;i=0;show()};return b}))}
const step=n=>{i=(i+n+D[k].stories.length)%D[k].stories.length;show()};$('screen').onclick=()=>step(1);
onkeydown=e=>{if(e.key==='ArrowRight')step(1);else if(e.key==='ArrowLeft')step(-1);else if(e.key===' '){e.preventDefault();if(t){clearInterval(t);t=0}else t=setInterval(()=>step(1),1400)}
else if('1234'.includes(e.key)){const x=Object.keys(D)[+e.key-1];if(x){k=x;i=0;show()}}};show();</script>
"""


def play_page(all_stories):
    import json

    data = {}
    for key, items in all_stories.items():
        shots = []
        for name, caption in items:
            buffer = io.BytesIO()
            screen(name).save(buffer, "PNG")
            shots.append((name, caption, "data:image/png;base64," + base64.b64encode(buffer.getvalue()).decode()))
        data[key] = {"name": NAMES[key], "stories": shots}
    (OUT / "play.html").write_text(PAGE.replace("__DATA__", json.dumps(data)))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    all_stories = stories()
    for key, items in all_stories.items():
        sheet_of(key, items)
    overview(all_stories)
    play_page(all_stories)
    print(OUT)


if __name__ == "__main__":
    main()
