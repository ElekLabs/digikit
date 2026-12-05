"""The OLED as the suite reads it: pixels of the 1024-byte shadow buffer, and short hashes of screen regions ("marks") that tell where the UI is.

Before any key that changes something (YES in a menu), the suite checks a mark: the left page title, or the label of the highlighted list row.
The marks are learned once on the emulator, which runs the same image as the device (`--learn-marks`), and kept in `marks.json` (hashes only, no
pixels). A mark that does not match stops the test before the key is pressed.
"""

from __future__ import annotations

import hashlib
import json
from pathlib import Path

W, H = 128, 64
MARKS_FILE = Path(__file__).with_name("marks.json")
# the list area of a menu page (right of the page title) and the label part of a row (left of the value)
LIST_X0, LIST_X1, LABEL_X1 = 40, 119, 100


def px(frame: bytes, x: int, y: int) -> bool:
    """Pixel (x, y) of the shadow buffer: byte (7 - y / 8) + 8 x, bit y mod 8 (tools/device/dkscreen.py)."""
    return bool(frame[(7 - y // 8) + 8 * x] >> (y % 8) & 1)


def region_hash(frame: bytes, x0: int, y0: int, x1: int, y1: int) -> str:
    bits = bytes(px(frame, x, y) for y in range(y0, y1) for x in range(x0, x1))
    return hashlib.sha256(bits).hexdigest()[:16]


def title(frame: bytes) -> str:
    """The left page title of a menu page (DIGIKIT, VOICES, ...)."""
    return region_hash(frame, 0, 0, 38, 16)


def bar(frame: bytes) -> str:
    """The top bar across the screen (a list's title, a dialog's)."""
    return region_hash(frame, 0, 0, W, 10)


def list_title(frame: bytes) -> str:
    """The title of a list page without the scroll mark at the right end (it shows when the list holds more rows than the screen)."""
    return region_hash(
        frame, 0, 0, W - 16, 8
    )  # the bar alone: the first row starts right under it


def labels(frame: bytes) -> str:
    """The bottom label row of a machine page (TUNE PLAY ... / STRT LEN SPEED): which page is open."""
    return region_hash(
        frame, 0, 56, 20, 64
    )  # the label under the level meter (page 1 LEV); knob labels turn into values


def dialog(frame: bytes) -> str | None:
    """A choice dialog over a menu page: the page title stays, and either no list row is highlighted across the list (a tall dialog) or the
    dialog's frame stands in the list area (a small one, over the highlighted row: a lit column of 24 pixels or more)."""
    return title(frame) if highlighted(frame) is None or framed(frame) else None


def framed(frame: bytes) -> bool:
    """A dialog box's side in the list area: a column with 24 or more lit pixels in a row (text and rows are shorter)."""
    for x in range(LIST_X0, LIST_X1):
        run = 0
        for y in range(H):
            run = run + 1 if px(frame, x, y) else 0
            if run >= 24:
                return True
    return False


def highlighted(frame: bytes) -> tuple[int, int] | None:
    """(top, height) of the inverted row in the list area, or None."""
    full = [
        sum(px(frame, x, y) for x in range(LIST_X0 + 2, LIST_X1 - 2))
        >= 0.5 * (LIST_X1 - LIST_X0 - 4)
        for y in range(H)
    ]
    y = 0
    while y < H:
        if full[y]:
            top = y
            while y < H and full[y]:
                y += 1
            if y - top >= 7:
                return top, y - top
        y += 1
    return None


def row(frame: bytes) -> str | None:
    """The label of the highlighted row (its value left out), or None when no row is highlighted."""
    h = highlighted(frame)
    if h is None:
        return None
    return region_hash(frame, LIST_X0, h[0], LABEL_X1, h[0] + h[1])


def changed_columns(a: bytes, b: bytes, y0: int = 12, y1: int = 54) -> list[int]:
    """The columns where two frames differ between rows Y0 and Y1."""
    return [
        x for x in range(W) if any(px(a, x, y) != px(b, x, y) for y in range(y0, y1))
    ]


def load_marks() -> dict[str, str]:
    return json.loads(MARKS_FILE.read_text()) if MARKS_FILE.is_file() else {}


def save_marks(marks: dict[str, str]) -> None:
    MARKS_FILE.write_text(json.dumps(dict(sorted(marks.items())), indent=1) + "\n")
