"""A loop with its own first frame or a fade in the fine reader (sdk/dsp/sample/loop_reads.inc) on the concrete core against
its model, block after block."""

from dataclasses import replace

import numpy as np
import pytest
from patchkit import test_dsp_sample_fine_kernel as fine
from support import fine_reader_ref as ref
from support import loop_fade_ref as ideal

from tools.patchkit.dsp_sample_ref import Cursor

pytestmark = pytest.mark.integration

ONE, LOOP, FRAMES, STATE = fine.ONE, fine.LOOP, fine.FRAMES, fine.STATE
ASKED = STATE + 6 + 46  # DK_SAMPLE_FINE_LOOP, DK_SAMPLE_FINE_FADE


@pytest.fixture(scope="module")
def linked():
    return fine.build()


def run(linked, start, end, index, blocks, mono=False):
    """Play `blocks` of (rate, loop's first frame, fade) or (rate, first, fade, end) from `index`, checking every block's
    outputs and cursor against the model. Returns the instruction counts."""
    planes = fine.noise()
    if mono:
        planes = [planes[0], planes[0]]
    cursor = Cursor(start, end, index, 0, 0, LOOP)
    voice = fine.Voice(linked, planes, cursor, mono)
    state = ref.State()
    counts = []
    for number, (rate, first, fade, *moved) in enumerate(blocks):
        cursor = replace(cursor, rate=rate, done=cursor.done | LOOP)
        if moved:
            cursor = replace(cursor, end=moved[0])
        voice.seek(cursor)
        voice.session.poke(ASKED, first)
        voice.session.poke(ASKED + 1, fade)
        want, cursor, state = ref.block(planes, cursor, state, (first, fade))
        got, words, count = voice.block()
        label = f"block {number} rate {rate} first {first} fade {fade}"
        assert got == [w.view(np.uint32).tolist() for w in want], label
        assert words == [v & 0xFFFFFFFF for v in vars(cursor).values()], label
        counts.append(count)
    return counts


RATES = [ONE // 16, ONE, 87480, 3 * ONE, 16 * ONE]
# short loops (to 251 frames) go round a copy of their frames, longer ones are read pass by pass
LENGTHS = [2, 3, 5, 31, 101, 250, 251, 252, 253, 520]
START, FIRST = 300, 600


def note(rate, length):
    """(start, end, index): a note that starts 5 frames before its loop, or at the loop's end backwards."""
    end = FIRST + length
    return START, end, end - 1 if rate < 0 else FIRST - 5


@pytest.mark.parametrize("rate", RATES + [-r for r in RATES])
@pytest.mark.parametrize("length", LENGTHS)
def test_a_loop_of_its_own_with_half_a_fade(linked, rate, length):
    start, end, index = note(rate, length)
    run(linked, start, end, index, [(rate, FIRST, length // 2)] * 4)


@pytest.mark.parametrize("rate", [87480, -87480, 16 * ONE, -16 * ONE, ONE, -ONE])
@pytest.mark.parametrize("length", [2, 101, 251, 252, 520])
def test_a_loop_of_its_own_without_a_fade(linked, rate, length):
    start, end, index = note(rate, length)
    run(linked, start, end, index, [(rate, FIRST, 0)] * 4)


@pytest.mark.parametrize("rate", [ONE // 2, -ONE // 2, 2 * ONE, -16 * ONE])
@pytest.mark.parametrize("fade", [1, 2, 3, 7])
@pytest.mark.parametrize("length", [40, 300])
def test_short_fades_and_a_loop_from_start(linked, rate, fade, length):
    end = FIRST + length
    index = end - 1 if rate < 0 else end - 30
    run(linked, FIRST, end, index, [(rate, 0, fade)] * 3)


@pytest.mark.parametrize("direction", [1, -1], ids=["forward", "reverse"])
@pytest.mark.parametrize("length", [101, 400])
def test_the_glide_out_of_the_original_pitch_in_a_fade(linked, direction, length):
    end = FIRST + length
    index = FIRST + 20 if direction < 0 else end - 40
    rates = [ONE, ONE, ONE, 66000, 65700, ONE, 65300, 2 * ONE, ONE]
    run(linked, START, end, index, [(direction * r, FIRST, length // 2) for r in rates])


@pytest.mark.parametrize("rate", [ONE, 87480, -87480])
@pytest.mark.parametrize("length", [101, 700])
def test_the_loop_and_the_fade_moved_under_a_note(linked, rate, length):
    end = FIRST + length
    index = end - 1 if rate < 0 else FIRST
    half = length // 2
    blocks = [(rate, FIRST, half), (rate, FIRST, half)]
    # another fade over the same loop, then another first frame, then another end, then no fade and no loop of its own
    blocks += [(rate, FIRST, 9)] * 3
    blocks += [(rate, FIRST + 30, 20)] * 2
    blocks += [(rate, FIRST + 30, 20, end - 10)] * 2
    blocks += [(rate, FIRST, half, end)] * 2 + [(rate, 0, 0)] * 2
    run(linked, START, end, index, blocks)


@pytest.mark.parametrize("seed", range(12))
def test_random_notes(linked, seed):
    rng = np.random.default_rng(seed)
    for _ in range(12):
        length = int(rng.integers(2, 521))
        first = int(rng.integers(600, 900))
        start = first - int(rng.integers(0, 3) and rng.integers(0, 300))
        fade = int(rng.choice([0, 1, length // 2, rng.integers(0, length // 2 + 1)]))
        end = first + length
        rate = int(2 ** rng.uniform(12, 20))
        reverse = bool(rng.integers(0, 2))
        exact = rng.integers(0, 4) == 0
        rate = (ONE if exact else rate) * (-1 if reverse else 1)
        index = end - 1 if reverse else int(rng.integers(start, end))
        run(linked, start, end, index, [(rate, first, fade)] * 3, mono=seed % 4 == 0)


@pytest.mark.parametrize("fade", [1, 2, 50, 100, 101])
@pytest.mark.parametrize("length", [202, 600])
@pytest.mark.parametrize("rate", [ONE, 98193])
@pytest.mark.parametrize("direction", [1, -1], ids=["forward", "reverse"])
def test_a_fade_stays_near_the_whole_note_model(linked, direction, rate, length, fade):
    """A weight that wrapped would be a step of the whole signal, which the block model above would share."""
    k = np.arange(FRAMES)
    tone = np.rint(16000 * np.sin(2 * np.pi * k / 97.3)).astype(np.int16)
    end = FIRST + length
    index = end - 1 if direction < 0 else FIRST
    cursor = Cursor(FIRST, end, index, 0, direction * rate, LOOP)
    voice = fine.Voice(linked, [tone, tone], cursor)
    out = []
    for _ in range((length * ONE // rate) // 32 + 3):
        voice.seek_rate(direction * rate, LOOP)
        voice.session.poke(ASKED, FIRST)
        voice.session.poke(ASKED + 1, fade)
        out.append(np.array(voice.block()[0], np.uint32).view(np.float32)[0])
    got = np.concatenate(out) * 32768.0
    args = (tone.astype(np.int64), FIRST, FIRST, end, fade, rate / ONE, len(got))
    want = ideal.play(*args, direction < 0)
    # a fade of a frame or two is a step in both; behind the note's first outputs, whose history is held
    if fade > 2:
        assert np.max(np.abs(got - want)[16:]) < 600


def reads_of(linked, start, end, index, blocks, plane, words):
    """True when a call of the note reads a word of `words` (a range of word offsets into plane `plane`)."""
    cursor = Cursor(start, end, index, 0, 0, LOOP)
    voice = fine.Voice(linked, fine.noise(), cursor)
    voice.session.record_reads(voice.bases[plane] + words.start, len(words))
    hit = False
    for rate, first, fade in blocks:
        voice.seek_rate(rate, LOOP)
        voice.session.poke(ASKED, first)
        voice.session.poke(ASKED + 1, fade)
        voice.block()
        hit = hit or bool(voice.session.stores)
    return hit


# (start, first, end, fade, rates): the frames a note may read are those of loop_reads.inc's limits
BOUNDS = [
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
    "case", BOUNDS, ids=[f"{c[0]}-{c[2]}-{c[4][0]}" for c in BOUNDS]
)
def test_no_word_outside_the_limits_is_read(linked, case):
    start, first, end, fade, rates = case
    reverse = rates[0] < 0
    low = start if reverse else min(start, first - fade)
    high = end + fade if reverse else end
    index = end - 1 if reverse else start
    blocks = [(rate, first, fade) for rate in rates]
    inside = range(low // 2, (high + 1) // 2)
    for plane in (0, 1):
        # the control: the watchpoint fires for the note's own words
        assert reads_of(linked, start, end, index, blocks, plane, inside)
        for words in (
            range(inside.start - 8, inside.start),
            range(inside.stop, inside.stop + 8),
        ):
            assert not reads_of(linked, start, end, index, blocks, plane, words), words
