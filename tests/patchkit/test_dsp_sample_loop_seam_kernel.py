"""A loop of the assembled fine reader sounds the same wherever the block boundaries fall and on every pass, and a fade never
clips. No model here: the reader is compared with itself."""

import numpy as np
import pytest
from patchkit import test_dsp_sample_fine_kernel as fine

from tools.patchkit.dsp_sample_ref import Cursor

pytestmark = pytest.mark.integration

ONE, LOOP = fine.ONE, fine.LOOP
ASKED = fine.STATE + 6 + 46  # DK_SAMPLE_FINE_LOOP, DK_SAMPLE_FINE_FADE
FORCE = ASKED + 4  # the fade in force
FIRST, FRAMES = 2000, 4096
# outputs of a render, and where its loop is reached: the core is slow, so only as far as the loop's events
OUTPUTS, EVENT = 288, 120
STEP = 1 / 32768


@pytest.fixture(scope="module")
def linked():
    return fine.build()


def noise():
    return np.random.default_rng(3).integers(-32768, 32768, FRAMES).astype(np.int16)


class Note:
    """One note of a loop [first, first + length), its own first frame or (`plain`) from start."""

    def __init__(self, linked, length, fade, reverse, index, plain=False, x=None):
        x = noise() if x is None else x
        start = FIRST if plain else 0
        cursor = Cursor(start, FIRST + length, index, 0, 0, LOOP)
        self.voice = fine.Voice(linked, [x, x], cursor, mono=True)
        self.asked = (0 if plain else FIRST, fade)
        self.way = -1 if reverse else 1

    def block(self, rate):
        self.voice.seek_rate(self.way * rate, LOOP)
        for i, word in enumerate(self.asked):
            self.voice.session.poke(ASKED + i, word)
        return np.array(self.voice.block()[0][0], np.uint32).view(np.float32)

    def play(self, rate, outputs):
        return np.concatenate([self.block(rate) for _ in range(-(-outputs // 32))])


def starts(length, rate, reverse):
    """Where a note begins: EVENT outputs ahead of the loop (backwards at its end), and as far ahead of the point where it
    goes round."""
    way = int(EVENT * rate)
    if reverse:
        return [FIRST + length - 1, FIRST + min(length - 1, way)]
    return [FIRST - way, FIRST + max(0, length - way)]


def shifted_matches(linked, length, fade, rate, reverse, index, shifts, plain=False):
    """The note with every block boundary `k` outputs later: its first block plays k / 32 of the rate, so the cursor goes k
    outputs' way. From its fourth block on (behind the change of rate) it must give the base note's outputs."""
    step = int(round(rate * ONE))

    def make():
        return Note(linked, length, fade, reverse, index, plain)

    base = make().play(step, OUTPUTS + 32)
    tolerance = 1.5 * STEP if fade else 0
    for k in shifts:
        note = make()
        note.block(step * k // 32)
        got = note.play(step, OUTPUTS - 32)[64:]
        want = base[k + 64 : k + 64 + len(got)]
        worst = np.abs(got - want)
        assert worst.max() <= tolerance, (k, int(worst.argmax()), worst.max() / STEP)


RATES = [1 / 16, 0.5, 1.5, 16]
CASES = [
    (length, fade, rate, reverse)
    for length in (40, 100, 251, 252, 1000)
    for fade in (0, length // 2)
    for rate in RATES
    for reverse in (False, True)
]


@pytest.mark.parametrize("case", range(len(CASES)), ids=[str(c) for c in CASES])
def test_block_boundaries_do_not_show(linked, case):
    length, fade, rate, reverse = CASES[case]
    # a shift a render, so that the cases take all of 1 to 31 between them
    for i, index in enumerate(starts(length, rate, reverse)):
        shift = 1 + (case * 2 + i) * 7 % 31
        shifted_matches(linked, length, fade, rate, reverse, index, (shift,))


@pytest.mark.parametrize(
    "fade, reverse", [(0, True), (50, False)], ids=["reverse", "forward-fade"]
)
def test_every_shift_of_one_note(linked, fade, reverse):
    index = starts(100, 1.5, reverse)[0]
    shifted_matches(linked, 100, fade, 1.5, reverse, index, range(1, 32))


@pytest.mark.parametrize("reverse", [False, True], ids=["forward", "reverse"])
@pytest.mark.parametrize("rate", [1 / 16, 1.5])
@pytest.mark.parametrize("length", [40, 251, 600])
def test_block_boundaries_of_a_loop_from_start(linked, length, rate, reverse):
    index = FIRST + length - 1 if reverse else FIRST
    shifted_matches(linked, length, 0, rate, reverse, index, (1, 13, 31), plain=True)


@pytest.mark.parametrize("reverse", [False, True], ids=["forward", "reverse"])
@pytest.mark.parametrize("faded", [False, True], ids=["plain", "fade"])
# (length of the loop, outputs of a pass): the rate is exact
@pytest.mark.parametrize(
    "length, period", [(40, 80), (100, 25), (251, 502), (252, 168), (1000, 100)]
)
def test_every_pass_is_the_same(linked, length, period, faded, reverse):
    step = length * ONE // period
    assert step * period == length * ONE
    index = FIRST + length - 1 if reverse else FIRST
    note = Note(linked, length, length // 2 if faded else 0, reverse, index)
    settled = period + 64  # behind the first pass
    out = note.play(step, settled + 2 * period)
    first, again = (out[settled + n * period :][:period] for n in (0, 1))
    assert np.abs(again - first).max() <= (1.5 * STEP if faded else 0)


@pytest.mark.parametrize("reverse", [False, True], ids=["forward", "reverse"])
@pytest.mark.parametrize("length", [101, 251, 252, 600])
def test_a_fade_of_two_loud_places_does_not_clip(linked, length, reverse):
    loud = np.full(FRAMES, 32000, np.int16)
    index = FIRST + length - 1 if reverse else FIRST
    note = Note(linked, length, length // 2, reverse, index, x=loud)
    out = note.play(98193, int(3 * length / 1.5))
    # the middle of an equal power fade of two equal places: 1.414 times the level
    assert abs(out.max() * 32768 / 32000 - 1.414) < 0.02


@pytest.mark.parametrize("reverse", [False, True], ids=["forward", "reverse"])
@pytest.mark.parametrize(
    "length, first, fade, kept",
    [(10, FIRST, 40, 10), (300, FIRST, 4000, 300), (300, 100, 200, 100)],
    ids=["past-the-loop", "long", "past-frame-0"],
)
def test_the_reader_cuts_a_fade_to_what_it_can_hold(
    linked, length, first, fade, kept, reverse
):
    x = noise()
    cursor = Cursor(first, first + length, first + length - 1, 0, 0, LOOP)
    voice = fine.Voice(linked, [x, x], cursor, mono=True)
    voice.seek_rate(-98193 if reverse else 98193, LOOP)
    voice.session.poke(ASKED, first)
    voice.session.poke(ASKED + 1, fade)
    voice.block()
    # backwards the fade reads behind the end, so frame 0 does not cut it
    assert voice.session.peek(FORCE) == (min(fade, length) if reverse else kept)
