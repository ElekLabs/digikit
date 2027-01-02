"""A note that starts at a frame inside the sample, on the assembled linear and fine readers: the first block follows the
signal from that frame on."""

import numpy as np
import pytest
from patchkit import test_dsp_sample_fine_kernel as fine

from tools.patchkit.dsp_sample_ref import Cursor

pytestmark = pytest.mark.integration

FORWARD_START, REVERSE_START = 800, 1600
ASKED = fine.STATE + 6 + 46  # DK_SAMPLE_FINE_LOOP, DK_SAMPLE_FINE_FADE
RATES = [0.5, 1.5, 2.0, 2.99, 16.0]


# Signals over t = outputs since the note began, so that every rate shows the same curve.
def ramp(t, rate):
    return -8000 + 400 * t


def attack(t, rate):
    """From silent to full in 8 outputs, or in 16 frames where that is longer."""
    return -12000 * np.cos(np.pi * np.clip(t / max(8, 16 / rate), 0, 1))


# The largest error in the first block, in int16 steps: (linear, fine). The fine reader rounds the corner that the held
# frames make at the start of the ramp.
TOLERANCE = {ramp: (1, 70), attack: (60, 35)}


@pytest.fixture(scope="module")
def linked():
    return fine.build()


def first_block(linked, entry, shape, rate, reverse, loop):
    """The 32 outputs of the note's first block in int16 steps. `loop`: None, "loop" (from start) or "own" (a first frame of
    its own, and forward a fade that stays ahead of the note's start)."""
    start, way = (REVERSE_START, -1) if reverse else (FORWARD_START, 1)
    step = int(round(rate * fine.ONE))
    # frames since the start along the way the note plays; behind it lies something that must not be heard
    since = way * (np.arange(fine.FRAMES) - start)
    x = np.where(since < 0, 20000, shape(since * fine.ONE / step, rate))
    x = np.rint(np.clip(x, -32768, 32767)).astype(np.int16)
    lo, hi = (0, start + 1) if reverse else (start, fine.FRAMES)
    cursor = Cursor(lo, hi, start, 0, way * step, fine.LOOP if loop else 0)
    voice = fine.Voice(linked, [x, x], cursor, mono=True)
    if loop == "own":
        voice.session.poke(ASKED, lo + 200)
        voice.session.poke(ASKED + 1, 0 if reverse else 100)
    out, _, _ = voice.block(entry)
    return np.array(out[0], np.uint32).view(np.float32).astype(np.float64) * 32768


@pytest.mark.parametrize("loop", [None, "loop", "own"], ids=["once", "loop", "own"])
@pytest.mark.parametrize("reverse", [False, True], ids=["forward", "reverse"])
@pytest.mark.parametrize("rate", RATES)
@pytest.mark.parametrize("shape", [ramp, attack])
@pytest.mark.parametrize("reader", ["_linear_h", "_fine_h"], ids=["linear", "fine"])
def test_a_note_starts_on_the_signal(linked, reader, shape, rate, reverse, loop):
    got = first_block(linked, reader, shape, rate, reverse, loop)
    ideal = shape(np.arange(32.0), rate)
    tolerance = TOLERANCE[shape][reader == "_fine_h"]
    assert np.abs(got - ideal).max() <= tolerance
    rising = 32 if shape is ramp else 8
    assert np.diff(got[:rising]).min() > 0, "an output stands still"
    assert np.diff(got).max() <= np.diff(ideal).max() + tolerance
