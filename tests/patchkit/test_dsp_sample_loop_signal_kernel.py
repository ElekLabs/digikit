"""Loops of the assembled fine reader against the signal they should be (support/loop_signal.py), and what no value of the
caller may make it do: step, or read outside the sample."""

import numpy as np
import pytest
from patchkit import test_dsp_sample_fine_kernel as fine
from support import loop_signal

from tools.patchkit.dsp_sample_ref import Cursor

pytestmark = pytest.mark.integration

ONE, LOOP, STATE = fine.ONE, fine.LOOP, fine.STATE
ASKED = STATE + 6 + 46  # DK_SAMPLE_FINE_LOOP, DK_SAMPLE_FINE_FADE
FRAMES, START, FIRST = 2400, 300, 600
RATES = [ONE // 16, ONE, 87480, 3 * ONE, 16 * ONE]
BOTH = RATES + [-r for r in RATES]
AMP = 16000
EXACT, FADED = 0.01, 100.0


def tolerance(rate, fade):
    """A frame off the signal is far more than this. The reader weighs a fade by the output, the judge by the frame: they
    part by what a weight moves in the frames of an output."""
    return FADED + 0.6 * AMP * abs(rate) / ONE / fade if fade else EXACT


@pytest.fixture(scope="module")
def linked():
    return fine.build()


def noise():
    return np.random.default_rng(1).integers(-32768, 32768, FRAMES).astype(np.int16)


def tone(period=97.3):
    k = np.arange(FRAMES)
    return np.rint(AMP * np.sin(2 * np.pi * k / period)).astype(np.int16)


class Note:
    """One note on the core. A block takes what a caller may change: rate, first, fade and end."""

    def __init__(self, linked, x, start, end, index, mono=True):
        cursor = Cursor(start, end, index, 0, 0, LOOP)
        self.voice = fine.Voice(linked, [x, x], cursor, mono)

    def block(self, rate, first=0, fade=0, end=None):
        self.voice.seek_rate(rate, LOOP)
        self.voice.session.poke(ASKED, first)
        self.voice.session.poke(ASKED + 1, fade)
        if end is not None:
            self.voice.session.poke(STATE + 1, end)
        out = self.voice.block()[0][0]
        return np.array(out, np.uint32).view(np.float32) * 32768.0

    def cursor(self):
        return [self.voice.session.peek(STATE + i) for i in (2, 3)]


def judged(linked, x, start, first, end, fade, rates, index=None):
    """Play one block for each of `rates` (all one way) and compare every output and the cursor with the signal."""
    reverse = rates[0] < 0
    origin = end - 1 if reverse else start
    # a note that starts inside its piece is the same signal from further along it
    done = 0 if index is None else abs(index - origin)
    note = Note(linked, x, start, end, origin if index is None else index)
    got = np.concatenate([note.block(rate, first, fade) for rate in rates])
    loop_from = first or start
    speeds = np.array(rates) / ONE
    want = loop_signal.heard(x, start, loop_from, end, fade, reverse, speeds, done)
    at = origin * ONE + (-1 if reverse else 1) * (
        done * ONE + 32 * sum(abs(r) for r in rates)
    )
    if at < loop_from * ONE if reverse else at >= end * ONE:
        at = loop_from * ONE + (at - loop_from * ONE) % ((end - loop_from) * ONE)
    assert note.cursor() == [at // ONE, at % ONE]
    return np.abs(got - want)


def step_of(rate, length):
    """True where the reads wrap: an output does not step over the whole loop."""
    return abs(rate) >> 16 < length


@pytest.mark.parametrize("rate", BOTH)
@pytest.mark.parametrize("length", [2, 3, 4, 5, 31, 101, 250, 251, 252, 253, 520])
@pytest.mark.parametrize("own", [True, False], ids=["own", "from-start"])
def test_a_loop_without_a_fade_is_the_signal(linked, rate, length, own):
    if not step_of(rate, length):
        pytest.skip("an output steps over the loop: the voice has no seam to judge")
    tiny = length < 5
    start = (FIRST - 4 if tiny else START) if own else FIRST
    first = FIRST if own else 0
    rates = [rate] * (8 if tiny else 4)
    error = judged(linked, noise(), start, first, FIRST + length, 0, rates)
    # under a note's first pass through it, a loop of under 5 frames holds its far frame; at the note's own pitch the
    # reads are frames, so nothing is held
    held = tiny and abs(rate) != ONE
    settled = 12 + (FIRST - start + length) * ONE // abs(rate) if held else 0
    assert error[settled:].max() <= EXACT


@pytest.mark.parametrize("rate", BOTH)
@pytest.mark.parametrize("length", [101, 250, 251, 252, 253, 520])
@pytest.mark.parametrize("fade", ["half", 20])
def test_a_faded_loop_is_the_signal(linked, rate, length, fade):
    fade = length // 2 if fade == "half" else fade
    error = judged(linked, tone(), START, FIRST, FIRST + length, fade, [rate] * 4)
    assert error.max() <= tolerance(rate, fade)


@pytest.mark.parametrize("direction", [1, -1], ids=["forward", "reverse"])
@pytest.mark.parametrize("length", [101, 400])
def test_the_glide_out_of_the_original_pitch_in_a_fade(linked, direction, length):
    end = FIRST + length
    index = FIRST + 20 if direction < 0 else end - 40
    rates = [ONE, ONE, ONE, 66000, 65700, ONE, 65300, 2 * ONE, ONE]
    signed = [direction * r for r in rates]
    error = judged(linked, tone(), START, FIRST, end, length // 2, signed, index)
    assert error.max() <= tolerance(2 * ONE, length // 2)


@pytest.mark.parametrize("seed", range(12))
def test_random_notes(linked, seed):
    rng = np.random.default_rng(seed)
    checked = 0
    while checked < 6:
        length = int(rng.integers(5, 521))
        first = int(rng.integers(600, 900))
        start = first - int(rng.integers(0, 3) and rng.integers(0, 300))
        fade = int(rng.choice([0, 0, length // 2, rng.integers(20, 300)]))
        fade = min(fade, length // 2)
        rate = ONE if rng.integers(0, 4) == 0 else int(2 ** rng.uniform(12, 20))
        rate *= -1 if rng.integers(0, 2) else 1
        if not step_of(rate, length) or 0 < fade < 20:
            continue
        checked += 1
        x = tone() if fade else noise()
        error = judged(linked, x, start, first, first + length, fade, [rate] * 3)
        assert error.max() <= tolerance(rate, fade), (length, first, fade, rate)


PERIOD = 20


def level_kept(got, start, first, end, reverse, rate, margin=5 * FADED):
    """Every loop and fade here is whole periods of the tone, so a fade mixes the tone with itself: at every output the
    level is between once and 1.414 times the tone's. A step, a dip or a wrong frame is outside that. (A note's first
    outputs have the attack test.)"""
    speeds = np.full(len(got) // 32, rate / ONE)
    x = tone(PERIOD)
    want = loop_signal.heard(x, start, first, end, 0, reverse, speeds)[12:]
    with_it = got[12:] * np.sign(want)
    assert np.all(with_it >= np.abs(want) - margin)
    assert np.all(with_it <= 1.415 * np.abs(want) + margin)


@pytest.mark.parametrize("rate", [ONE, 87480, -87480])
@pytest.mark.parametrize("length", [100, 700])
def test_the_loop_and_the_fade_moved_under_a_note(linked, rate, length):
    end = FIRST + length
    index = end - 1 if rate < 0 else FIRST
    half = length // 40 * 20
    note = Note(linked, tone(PERIOD), START, end, index)
    wider = (
        end + 20
    )  # END only moves away: moved onto the cursor it would end the voice
    moves = [(FIRST, half, end)] * 2 + [(FIRST, 20, end)] * 3
    moves += [(FIRST + 20, 20, end)] * 2 + [(FIRST + 20, 20, wider)] * 2
    moves += [(FIRST, half, wider)] * 2 + [(0, 0, wider)] * 2
    got = np.concatenate([note.block(rate, *move) for move in moves])
    level_kept(got, index, FIRST, end, rate < 0, rate)


@pytest.mark.parametrize("rate", [ONE // 2, -ONE // 2, 2 * ONE, -2 * ONE])
@pytest.mark.parametrize("fade", [1, 2, 3, 7])
@pytest.mark.parametrize("length", [40, 300])
def test_short_fades_and_a_loop_from_start(linked, rate, fade, length):
    """A fade of a few frames is a step in any signal, and reading it through the filters rings by up to a fifth: what it
    must not do is leave the two places it mixes."""
    end = FIRST + length
    index = end - 1 if rate < 0 else end - 40
    note = Note(linked, tone(PERIOD), FIRST, end, index)
    got = np.concatenate([note.block(rate, 0, fade) for _ in range(3)])
    level_kept(got, index, FIRST, end, rate < 0, rate, 0.2 * AMP)


def reads_of(linked, frames, cursor, asked, rates, words, plane):
    """True when a call of the note reads a word of `words` (word offsets into plane `plane`) of a sample of `frames`."""
    x = noise()
    voice = fine.Voice(linked, [x, noise()], cursor)
    voice.session.poke(fine.SOURCES + 2, frames)
    voice.session.record_reads(voice.bases[plane] + words.start, len(words))
    hit = False
    for rate in rates:
        voice.seek_rate(rate, cursor.done & LOOP)
        voice.session.poke(ASKED, asked[0] & 0xFFFFFFFF)
        voice.session.poke(ASKED + 1, asked[1] & 0xFFFFFFFF)
        voice.block()
        hit = hit or bool(voice.session.stores)
    return hit


def inside_only(linked, frames, cursor, asked, rates, low, high):
    """The note reads frames of [low, high) and none outside."""
    inside = range(low // 2, (high + 1) // 2)
    for plane in (0, 1):
        # the control: the watchpoint fires for the note's own words
        assert reads_of(linked, frames, cursor, asked, rates, inside, plane)
        for words in (
            range(inside.start - 8, inside.start),
            range(inside.stop, inside.stop + 8),
        ):
            assert not reads_of(linked, frames, cursor, asked, rates, words, plane), (
                words
            )


# (start, first, end, fade, rates): right values; the frames a note may read are those of its loop and fade
LIMITS = [
    (400, 600, 700, 50, [87480] * 3),
    (400, 600, 700, 50, [-87480] * 3),
    (400, 600, 700, 49, [-ONE] * 3),
    (580, 600, 701, 50, [ONE, ONE, 70000, 70000]),
    (600, 600, 1000, 200, [16 * ONE] * 3),
    (600, 600, 1000, 200, [-16 * ONE] * 3),
    (400, 600, 900, 0, [3 * ONE] * 3),
    (400, 600, 602, 1, [-3 * ONE] * 3),
    (600, 600, 640, 20, [ONE // 8] * 3),
]


@pytest.mark.parametrize(
    "case", LIMITS, ids=[f"{c[0]}-{c[2]}-{c[4][0]}" for c in LIMITS]
)
def test_no_word_outside_the_limits_is_read(linked, case):
    start, first, end, fade, rates = case
    reverse = rates[0] < 0
    low = start if reverse else min(start, first - fade)
    high = end + fade if reverse else end
    cursor = Cursor(start, end, end - 1 if reverse else start, 0, 0, LOOP)
    inside_only(linked, FRAMES, cursor, (first, fade), rates, low, high)


SAMPLE = 1000
# (start, end, index, first, fade): a caller's values that do not fit a sample of SAMPLE frames
WRONG = {
    "end-past-the-sample": (100, 5000, 990, 0, 0),
    "end-and-fade-past-the-sample": (600, 1000, 990, 700, 200),
    "fade-past-the-sample": (100, 900, 890, 200, 4000),
    "fade-before-frame-0": (100, 900, 110, 50, 4000),
    "start-before-frame-0": (-64, 900, 5, 0, 30),
    "first-past-the-end": (100, 900, 890, 5000, 100),
    "first-before-the-start": (400, 900, 410, 3, 300),
    "negative-fade": (100, 900, 890, 300, -50),
    "both-past-the-sample": (3000, 5000, 3000, 4000, 100),
}


@pytest.mark.parametrize("rate", [87480, -87480, 16 * ONE, -16 * ONE, ONE, -ONE])
@pytest.mark.parametrize("name", WRONG)
def test_no_word_outside_the_sample_is_read(linked, name, rate):
    start, end, index, first, fade = WRONG[name]
    cursor = Cursor(start, end, index, 0, 0, LOOP)
    rates = [rate] * 3
    inside = range(0, SAMPLE // 2)
    for plane in (0, 1):
        for words in (range(-8, 0), range(inside.stop, inside.stop + 2048)):
            args = (SAMPLE, cursor, (first, fade), rates, words, plane)
            assert not reads_of(linked, *args), words


def test_a_reset_voice_is_a_new_one(linked):
    x = noise()
    used = Note(linked, x, START, FIRST + 300, FIRST)
    for _ in range(3):
        used.block(-87480, FIRST, 100)
    cursor = Cursor(START, FIRST + 300, START, 0, 0, LOOP)
    used.voice.block("_reset_h")
    used.voice.seek(cursor)
    fresh = Note(linked, x, START, FIRST + 300, START)
    for _ in range(3):
        assert np.array_equal(used.block(87480), fresh.block(87480))
