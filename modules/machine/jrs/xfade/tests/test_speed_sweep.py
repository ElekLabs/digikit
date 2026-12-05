"""src/speed_sweep.c: a plain turn of SPEED sweeps the free words with each bar length in its place (between the free word below its speed
and the one above), lands on it with a step of at most one unit and passes it on a faster one, leaves it by one step, sends a bar length outside
the free range to the nearest end; FUNC steps bar length to bar length with 0 among them in speed order; the knob place of a value."""

import shutil
import subprocess

import pytest
from support.paths import REPO_ROOT

HERE = REPO_ROOT / "modules/machine/jrs/xfade"
MAIN = r"""
#include <assert.h>
#include "speed_sweep.h"
#define BAR(c) ((XFADE_SPEED_SYNC + (c)) << 8)
#define TOP XFADE_FREE_TOP
static void at(int32_t one, int32_t *s) { for (int c = 0; c < XFADE_BARS; c++) s[c] = one - 8192 * (3 - c); }
int main(void) {
    int32_t s[XFADE_BARS];
    /* 120 BPM, LEN 64 of a 2 s sample: 1 bar plays word 8284; 2 bars 92, 1/2 bar 16476, 1/4 bar 24668 in the sweep; 4 and 8 bars below it */
    at(8284, s);
    /* fine steps up: ... 8283, 8284, 1BAR, 8285 ... and back down: 8285, 1BAR, 8284 */
    assert(xfade_sweep_plain(8283, 1, s) == 8284);
    assert(xfade_sweep_plain(8284, 1, s) == BAR(3));
    assert(xfade_sweep_plain(BAR(3), 1, s) == 8285);
    assert(xfade_sweep_plain(8285, -1, s) == BAR(3));
    assert(xfade_sweep_plain(BAR(3), -1, s) == 8284);
    assert(xfade_sweep_plain(8284, -1, s) == 8283);
    /* a step of up to one unit that passes the place stops there; from the bar length the step counts from its place */
    assert(xfade_sweep_plain(8284 - 255, 256, s) == BAR(3));
    assert(xfade_sweep_plain(8284 - 256, 256, s) == 8284);
    assert(xfade_sweep_plain(8284 + 256, -256, s) == BAR(3));
    assert(xfade_sweep_plain(BAR(3), 256, s) == 8284 + 256);
    assert(xfade_sweep_plain(BAR(3), -256, s) == 8284 + 1 - 256);
    /* a faster step passes it: no stop, no jump */
    assert(xfade_sweep_plain(8200, 384, s) == 8584);
    assert(xfade_sweep_plain(8584, -384, s) == 8200);
    /* the ends: 0 and the top, the bar lengths in between */
    assert(xfade_sweep_plain(5, -8, s) == 0 && xfade_sweep_plain(TOP - 3, 200, s) == TOP && xfade_sweep_plain(TOP, 1, s) == TOP);
    assert(xfade_sweep_plain(91, 1, s) == 91 + 1 && xfade_sweep_plain(92, 1, s) == BAR(2) && xfade_sweep_plain(BAR(2), -1, s) == 92);
    assert(xfade_sweep_plain(24668, 1, s) == BAR(5));
    /* a bar length outside the sweep (4 bars: word -8100): any turn goes to the nearest end; the sweep never lands on it */
    assert(xfade_sweep_plain(BAR(1), 1, s) == 0 && xfade_sweep_plain(BAR(1), -1, s) == 0 && xfade_sweep_plain(BAR(0), 5, s) == 0);
    /* at 220 BPM 1/4 bar plays 31832, above the top (FUNC only): up the sweep stops at the top, the bar length goes to the top */
    at(8284 + 7163, s);
    assert(s[5] > TOP && s[5] <= 0x8000);
    assert(xfade_sweep_plain(TOP - 1, 1, s) == TOP && xfade_sweep_plain(BAR(5), -1, s) == TOP && xfade_sweep_plain(BAR(5), 1, s) == TOP);
    assert(xfade_sweep_func(TOP, 1, s) == BAR(5));
    /* a place on the last free word below the top is in the sweep; the place on the top word is not */
    at(TOP - 1 - 8192 * 2, s);
    assert(xfade_sweep_plain(TOP - 1, 1, s) == BAR(5) && xfade_sweep_plain(BAR(5), 1, s) == TOP && xfade_sweep_plain(TOP, -1, s) == BAR(5));
    at(TOP - 8192 * 2, s);
    assert(xfade_sweep_plain(TOP - 1, 1, s) == TOP && xfade_sweep_plain(BAR(5), -1, s) == TOP);
    /* a place on word 0 is in the sweep */
    at(8192 * 2, s);
    assert(xfade_sweep_plain(1, -1, s) == BAR(1) && xfade_sweep_plain(BAR(1), -1, s) == 0 && xfade_sweep_plain(0, 1, s) == BAR(1));
    /* no region: no stops; a bar length goes to the top */
    assert(xfade_sweep_plain(8284, 1, 0) == 8285 && xfade_sweep_plain(BAR(3), -1, 0) == TOP);
    /* a zero step keeps the value */
    assert(xfade_sweep_plain(BAR(3), 0, s) == BAR(3) && xfade_sweep_plain(77, 0, s) == 77);

    /* FUNC: from a free value the next bar length in the turn's direction (its place is above its word), then bar length to bar length */
    at(8284, s);
    assert(xfade_sweep_func(0x4000, 1, s) == BAR(4) && xfade_sweep_func(0x4000, -1, s) == BAR(3));
    assert(xfade_sweep_func(8284, 1, s) == BAR(3) && xfade_sweep_func(8285, -1, s) == BAR(3) && xfade_sweep_func(8284, -1, s) == BAR(2));
    assert(xfade_sweep_func(BAR(3), -1, s) == BAR(2) && xfade_sweep_func(BAR(2), -1, s) == BAR(1)); /* 4 bars: 0.25x .. 0.125x is in range */
    assert(xfade_sweep_func(BAR(1), -1, s) == BAR(1)); /* 8 bars need less than 0.125x */
    assert(xfade_sweep_func(BAR(4), 1, s) == BAR(5) && xfade_sweep_func(BAR(5), 1, s) == BAR(5));
    /* 0 (word 0x4000, no stretch) is a stop in speed order: 1 bar (8284), 0, 1/2 bar (16476) */
    assert(xfade_sweep_func(BAR(3), 1, s) == 0x4000 && xfade_sweep_func(BAR(4), -1, s) == 0x4000);
    assert(xfade_sweep_func(8000, 1, s) == BAR(3) && xfade_sweep_func(9000, 1, s) == 0x4000 && xfade_sweep_func(20000, -1, s) == BAR(4));
    assert(xfade_sweep_func(0x3fff, 1, s) == 0x4000 && xfade_sweep_func(0x4001, -1, s) == 0x4000);
    /* a bar length on 0's word or one word off: two stops, the bar length's place (above its word) after 0's or before it */
    at(0x4000, s);
    assert(xfade_sweep_func(0x3000, 1, s) == 0x4000 && xfade_sweep_func(0x4000, 1, s) == BAR(3) && xfade_sweep_func(BAR(3), -1, s) == 0x4000);
    assert(xfade_sweep_func(BAR(3), 1, s) == BAR(4) && xfade_sweep_func(BAR(4), -1, s) == BAR(3) && xfade_sweep_func(0x4000, -1, s) == BAR(2));
    at(0x3fff, s);
    assert(xfade_sweep_func(BAR(2), 1, s) == BAR(3) && xfade_sweep_func(BAR(3), 1, s) == 0x4000 && xfade_sweep_func(0x4000, -1, s) == BAR(3));
    at(0x4001, s);
    assert(xfade_sweep_func(0x4000, 1, s) == BAR(3) && xfade_sweep_func(BAR(3), -1, s) == 0x4000);
    at(8284, s);
    assert(xfade_sweep_func(BAR(0), 1, s) == BAR(1)); /* from a bar length out of range: the next one in range */
    /* the range ends: 0.125x (word -8192) and 8x (word 0xa000), each with XFADE_SYNC_EDGE words of slack (the DSP clamps to the end) */
    at(XFADE_SYNC_LO - XFADE_SYNC_EDGE + 8192 * 3, s); /* 8 bars (code 0) on the slow end */
    assert(xfade_sweep_func(BAR(1), -1, s) == BAR(0));
    at(XFADE_SYNC_LO - XFADE_SYNC_EDGE - 1 + 8192 * 3, s);
    assert(xfade_sweep_func(BAR(1), -1, s) == BAR(1));
    at(XFADE_SYNC_HI + XFADE_SYNC_EDGE - 8192 * 2, s); /* 1/4 bar (code 5) on the fast end */
    assert(xfade_sweep_func(BAR(4), 1, s) == BAR(5));
    at(XFADE_SYNC_HI + XFADE_SYNC_EDGE + 1 - 8192 * 2, s);
    assert(xfade_sweep_func(BAR(4), 1, s) == BAR(4));
    at(8284, s);
    /* the knob's place: a free value at itself, a bar length at its word, outside the free range at the nearest end, without stops at the top */
    assert(xfade_sweep_place(77, s) == 77 && xfade_sweep_place(BAR(3), s) == 8284 && xfade_sweep_place(BAR(0), s) == 0);
    at(8284 + 7163, s);
    assert(xfade_sweep_place(BAR(5), s) == TOP && xfade_sweep_place(BAR(4), s) == 8284 + 7163 + 8192 && xfade_sweep_place(BAR(3), 0) == TOP);
    at(8284, s);
    assert(xfade_sweep_func(0x4000, 1, 0) == BAR(3) && xfade_sweep_func(BAR(3), 1, 0) == BAR(4) && xfade_sweep_func(BAR(0), -1, 0) == BAR(0));
    return 0;
}
"""


@pytest.mark.skipif(shutil.which("cc") is None, reason="no host C compiler")
def test_the_sweep(tmp_path):
    (tmp_path / "main.c").write_text(MAIN)
    binary = tmp_path / "sweep"
    subprocess.run(
        ["cc", "-std=c99", "-Wall", "-Wextra", "-Werror", "-fsanitize=address,undefined", "-I", str(HERE / "src"),
         str(tmp_path / "main.c"), str(HERE / "src/speed_sweep.c"), "-o", str(binary)],
        check=True,
    )  # fmt: skip
    subprocess.run([str(binary)], check=True)
