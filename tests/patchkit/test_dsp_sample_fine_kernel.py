"""The fine reader (sdk/dsp/sample/pcm16_stereo_fine.inc) on the concrete core against its model, block after block."""

from dataclasses import replace

import numpy as np
import pytest
from support import fine_reader_ref as ref
from support.paths import REPO_ROOT

from tools.patchkit import pk_sharc, pk_toolchains
from tools.patchkit.dsp_sample_ref import Cursor

pytestmark = pytest.mark.integration

BASE = 0xB90000
SRC = 0x10001000
OUT = 0x08020000
RIGHT = OUT + 0x100
STATE = OUT + 0x200  # the six cursor words, then the reader's 53
SOURCES = OUT + 0x300
OUTPUTS = OUT + 0x310
STACK = OUT + 0x500
DATA = 0x08021000  # where the test puts the includes' .VAR data
SIZES = {
    "_dk_sinc6_table": 1536,
    "_dk_halfband_pair_table": 16,
    "_dk_fine_work": 174,
    "_dk_fine_fade": 64,
    "_dk_fine_fade_outs": 2,
    "_dk_fine_copy": 6,
    "_dk_fine_local": 18,
    "_dk_fine_held_cursor": 1,
    "_dk_fine_held_outputs": 1,
    "_dk_fine_plain": 1,
    "_dk_sinc6_first_in": 1,
    "_dk_sinc6_last_in": 1,
    "_dk_sinc6_early_l": 1,
    "_dk_sinc6_early_r": 1,
    "_dk_sinc6_gathered": 1,
    "_dk_sinc6_after": 1,
    "_dk_sinc6_behind": 1,
    "_dk_sinc6_window_l": 128,
    "_dk_sinc6_window_r": 128,
    "_dk_sinc6_base_l": 1,
    "_dk_sinc6_base_r": 1,
    "_dk_sinc6_window_first": 1,
    "_dk_sinc6_window_from": 1,
    "_dk_loop_reads_in": 129,
    "_dk_loop_reads_first": 1,
    "_dk_loop_reads_fade": 1,
    "_dk_loop_reads_inv": 1,
    "_dk_loop_reads_frames": 1,
    "_dk_loop_reads_entered": 1,
    "_dk_loop_reads_at": 1,
    "_dk_loop_reads_frac": 1,
    "_dk_loop_reads_step": 1,
    "_dk_loop_reads_step_frac": 1,
    "_dk_loop_reads_len": 1,
    "_dk_loop_reads_start": 1,
    "_dk_loop_reads_end": 1,
    "_dk_loop_reads_left": 1,
    "_dk_loop_reads_out": 1,
    "_dk_loop_reads_out0": 1,
    "_dk_loop_reads_pl": 1,
    "_dk_loop_reads_pr": 1,
    "_dk_loop_reads_wl": 1,
    "_dk_loop_reads_wr": 1,
    "_dk_loop_reads_n": 1,
    "_dk_loop_reads_fade_at": 1,
    "_dk_loop_reads_pass_n": 1,
    "_dk_loop_reads_before_n": 1,
    "_dk_loop_reads_pass_at": 1,
    "_dk_loop_reads_pass_frac": 1,
    "_dk_loop_reads_pass_k": 1,
    "_dk_loop_reads_wait_n": 1,
    "_dk_loop_reads_wait_m": 1,
    "_dk_loop_reads_wait_at": 1,
    "_dk_loop_reads_wait_frac": 1,
}
EXTERNS = {name: DATA + sum(list(SIZES.values())[:i]) for i, name in enumerate(SIZES)}
# a module's data symbols are byte addresses (the readers take short words through them)
SYMBOLS = {name: 4 * address for name, address in EXTERNS.items()}
FRAMES = 2401  # odd: the high half of the last word is no frame
GAP = 0x10000
SAVED = {f"R{n}": 0x7000 + n for n in (3, 5, 6, 7, 9, 10, 11, 13, 14, 15)}
SAVED.update({f"I{n}": OUT + 0x600 + 16 * n for n in (0, 1, 2, 3, 5, 8)})
SAVED.update({f"S{n}": 0x9000 + n for n in range(16)})
SAVED.update({"M1": 11, "M2": 12, "M3": 13, "B3": OUT + 0x650})
# MODE1 as the firmware start-up sets it.
CONSTS = {"M0": 0, "M5": 0, "M6": 1, "M7": 0xFFFFFFFF, "M14": 1, "MODE1": 0x1011800}
CONSTS.update({f"L{n}": 0 for n in range(8)})
REGS = {**SAVED, **CONSTS, "I6": 4 * STACK, "I7": 4 * STACK}
LOOP = 2
ONE = 65536

SOURCE = "\n".join(
    [
        "#define DK_BLOCK 32",
        '#include "dsp/contract/call.inc"',
        '#include "dsp/sample/float.inc"',
        '#include "dsp/sample/pcm16.inc"',
        '#include "dsp/sample/pcm16_stereo.inc"',
        '#include "dsp/sample/pcm16_stereo_fine.inc"',
        ".SECTION/PM seg_pmco;",
        ".GLOBAL _fine_h;",
        "_fine_h:",
        f"R4 = {SOURCES};",
        f"R8 = {OUTPUTS};",
        f"R12 = {STATE};",
        "DK_CALL(_dk_sample_pcm16_stereo_fine, _fine_after);",
        "RTS;",
        # the linear reader on the same voice
        ".GLOBAL _linear_h;",
        "_linear_h:",
        f"R4 = {SOURCES};",
        f"R8 = {OUTPUTS};",
        f"R12 = {STATE};",
        "DK_CALL(_dk_sample_pcm16_stereo_linear, _linear_after);",
        "RTS;",
        ".GLOBAL _reset_h;",
        "_reset_h:",
        f"R12 = {STATE};",
        "DK_CALL(_dk_sample_pcm16_stereo_fine_reset, _reset_after);",
        "RTS;",
    ]
)


def build():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = pk_sharc.expand_includes(SOURCE, [REPO_ROOT / "sdk"])
    return pk_sharc.build(text, BASE, SYMBOLS)[1]


@pytest.fixture(scope="module")
def linked():
    return build()


def noise():
    rng = np.random.default_rng(1)
    return [rng.integers(-32768, 32768, FRAMES).astype(np.int16) for _ in range(2)]


class Voice:
    """One voice of the routine on its own core: the planes, the cursor and the state stay between blocks."""

    def __init__(self, linked, planes, cursor, mono=False):
        self.session = pk_sharc.CallSession([linked], 0xB9F000)
        self.bases = [SRC, SRC if mono else SRC + GAP]
        for plane, base in zip(planes, self.bases, strict=False):
            odd = np.append(np.asarray(plane, "<i2"), [0x5A5A] * (len(plane) % 2))
            for i, word in enumerate(np.frombuffer(odd.astype("<i2"), "<u4")):
                self.session.poke(base + i, int(word))
        for name, words in (
            ("_dk_sinc6_table", ref.TABLE.ravel()),
            ("_dk_halfband_pair_table", ref.SIDES),
        ):
            for i, word in enumerate(words):
                self.session.poke(EXTERNS[name] + i, int(word) & 0xFFFFFFFF)
        fixed = [*self.bases, len(planes[0]), OUT, RIGHT]
        addresses = [SOURCES, SOURCES + 1, SOURCES + 2, OUTPUTS, OUTPUTS + 1]
        for address, word in zip(addresses, fixed, strict=True):
            self.session.poke(address, word)
        for i in range(59):
            self.session.poke(STATE + i, 0)
        self.seek(cursor)

    def seek(self, cursor):
        for i, value in enumerate(vars(cursor).values()):
            self.session.poke(STATE + i, value & 0xFFFFFFFF)

    def seek_rate(self, rate, done):
        """The rate and the done word of the next block, as a caller sets them; the cursor stays."""
        self.session.poke(STATE + 4, rate & 0xFFFFFFFF)
        self.session.poke(STATE + 5, done)

    def block(self, entry="_fine_h"):
        result = self.session.call(entry, REGS, max_steps=40000, read_regs=tuple(REGS))
        assert result["halt"]["reason"] == "breakpoint", result["halt"]
        assert {name: result["regs"][name] for name in REGS} == REGS
        out = [[self.session.peek(a + i) for i in range(32)] for a in (OUT, RIGHT)]
        words = [self.session.peek(STATE + i) for i in range(6)]
        return out, words, result["instructions"]


def run(linked, cursor, rates, mono=False, planes=None):
    """Play `rates` (one block each) from `cursor`, checking every block against the model. Returns the model's outputs
    and the instruction counts."""
    planes = planes or noise()
    if mono:
        planes = [planes[0], planes[0]]
    voice = Voice(linked, planes, cursor, mono)
    state = ref.State()
    outs, counts = [], []
    loop = cursor.done & LOOP
    for number, rate in enumerate(rates):
        cursor = replace(cursor, rate=rate, done=cursor.done | loop)
        voice.seek(cursor)
        want, cursor, state = ref.block(planes, cursor, state)
        got, words, count = voice.block()
        label = f"block {number} rate {rate}"
        # under a note's first pass a loop under 5 frames holds its far frame (the reader's header): the pin starts
        # behind that pass there
        length = cursor.end - cursor.start
        if not loop or length >= 5 or number * 32 * abs(rate) >= (length + 1) * ONE:
            assert got == [w.view(np.uint32).tolist() for w in want], label
        assert words == [v & 0xFFFFFFFF for v in vars(cursor).values()], label
        outs.append(want)
        counts.append(count)
    return np.concatenate(outs, axis=1), counts


RATES = [ONE // 16, ONE // 2 + 1, 87480, 2 * ONE, 196419, 16 * ONE]


@pytest.mark.parametrize("rate", RATES + [-r for r in RATES] + [1, 0])
@pytest.mark.parametrize("mono", [False, True], ids=["stereo", "mono"])
def test_inside_the_piece(linked, rate, mono):
    start = 2300 if rate < 0 else 40
    cursor = Cursor(0, FRAMES, start, 0, 0)
    run(linked, cursor, [rate] * (2 if abs(rate) > 4 * ONE else 3), mono)


@pytest.mark.parametrize(
    "rate", [ONE // 16, 87480, -87480, 3 * ONE, -3 * ONE, 16 * ONE]
)
@pytest.mark.parametrize("loop", [0, LOOP], ids=["once", "loop"])
@pytest.mark.parametrize("length", [1, 2, 3, 4, 5, 6, 7, 8, 40, 101])
def test_edges_short_pieces_and_loops(linked, rate, loop, length):
    index = 100 + (length - 1 if rate < 0 else 0)
    cursor = Cursor(100, 100 + length, index, 0, 0, loop)
    run(linked, cursor, [rate] * 3)


# The window (sample/sinc6_window.inc) holds 256 frames: a loop of 251 is copied out once, one of 252 or more is not.
@pytest.mark.parametrize("rate", [3 * ONE, 16 * ONE, -16 * ONE])
@pytest.mark.parametrize("length", [123, 251, 252, 600])
def test_loops_around_the_window(linked, rate, length):
    index = 100 + (length - 9 if rate > 0 else 8)
    cursor = Cursor(100, 100 + length, index, 0, 0, LOOP)
    run(linked, cursor, [rate] * 3)


# The reads behind a voice's last output run on far past the end of a one-shot, where they stand still (sinc6_stream.inc).
@pytest.mark.parametrize("rate", [16 * ONE, 48 * ONE + 12345, 64 * ONE])
@pytest.mark.parametrize("direction", [1, -1], ids=["forward", "reverse"])
def test_a_one_shot_far_past_its_end(linked, rate, direction):
    index = 1500 if direction < 0 else 40
    cursor = Cursor(16, 1532, index, 33333, 0)
    run(linked, cursor, [direction * rate] * 2)


@pytest.mark.parametrize(
    "cursor",
    [
        Cursor(0, FRAMES, 0, 0, 0),
        Cursor(0, FRAMES, FRAMES - 30, 5, 0),
        Cursor(0, 2000, 1990, 0, 0, LOOP),
        Cursor(1000, 1100, 1001, 0, 0, LOOP),
        Cursor(100, 100, 100, 0, 0),
        Cursor(100, 200, 200, 0, 0),
        Cursor(100, 200, 150, 0, 0, 1),
    ],
)
def test_start_end_seam_and_nothing_to_read(linked, cursor):
    back = cursor.index > (cursor.start + cursor.end) // 2 and cursor.done & LOOP == 0
    run(linked, cursor, [-87480 if back else 87480] * 3)


@pytest.mark.parametrize("direction", [1, -1], ids=["forward", "reverse"])
@pytest.mark.parametrize("loop", [0, LOOP], ids=["once", "loop"])
def test_the_original_pitch_and_the_glide_through_it(linked, direction, loop):
    cursor = Cursor(0, FRAMES, 1200, 0, 0, loop)
    steps = [ONE, ONE, ONE, 66000, 65700, ONE, 65300, ONE, 2 * ONE, ONE]
    run(linked, cursor, [direction * r for r in steps])


def test_the_original_pitch_is_the_linear_reader(linked):
    planes = noise()
    out, _ = run(linked, Cursor(0, FRAMES, 7, 0, 0), [ONE] * 3, planes=planes)
    assert np.array_equal(out[0], planes[0][7:103] / np.float32(32768))


def test_the_end_is_reached_from_direct_and_after_a_glide(linked):
    cursor = Cursor(0, 140, 40, 0, 0)
    run(linked, cursor, [ONE, ONE, 70000, 70000])
    run(linked, Cursor(0, 90, 40, 0, 0), [ONE, 70000, 70000])


def test_a_change_of_direction(linked):
    run(linked, Cursor(0, FRAMES, 500, 0, 0), [87480, 87480, -87480, -87480, 87480])
    run(linked, Cursor(100, 160, 130, 0, 0, LOOP), [87480, -87480, 3 * ONE, -ONE])


# (cursor, rates of the blocks): forward and reverse, once and looped, short pieces, both edges of a piece, rate 16
EDGES = {
    "start-forward": (Cursor(40, FRAMES, 40, 0, 0), [87480, 87480]),
    "end-forward": (Cursor(40, 100, 80, 0, 0), [87480]),
    "reverse-to-the-start": (Cursor(40, 400, 60, 0, 0), [-87480]),
    "reverse-from-the-end": (Cursor(40, 400, 399, 0, 0), [-87480, -87480]),
    "loop": (Cursor(100, 140, 130, 0, 0, LOOP), [87480] * 3),
    "reverse-loop": (Cursor(100, 140, 105, 0, 0, LOOP), [-87480] * 3),
    "two-frames": (Cursor(10, 12, 10, 0, 0, LOOP), [87480, -87480]),
    "three-frames-once": (Cursor(10, 13, 10, 0, 0), [ONE // 8, ONE // 8]),
    "rate-16": (Cursor(100, 130, 100, 0, 0, LOOP), [16 * ONE] * 3),
    "rate-16-reverse": (Cursor(100, 700, 120, 0, 0, LOOP), [-16 * ONE] * 3),
    "leaving-the-pitch": (Cursor(100, 140, 100, 0, 0, LOOP), [ONE, 66000, 66000]),
    "long-loop-far-up": (Cursor(100, 400, 380, 0, 0, LOOP), [16 * ONE] * 3),
    "five-frames-reverse": (Cursor(10, 15, 10, 0, 0, LOOP), [-87480] * 3),
    "far-past-the-end": (Cursor(40, 1500, 800, 0, 0), [48 * ONE] * 2),
    "far-below-the-start": (Cursor(40, 1500, 800, 0, 0), [-48 * ONE] * 2),
}


def reads_of(linked, cursor, rates, planes, plane, words):
    """True when a call of the note reads a word of `words` (a range of word offsets into plane `plane`)."""
    voice = Voice(linked, planes, cursor)
    voice.session.record_reads(voice.bases[plane] + words.start, len(words))
    hit = False
    loop = cursor.done & LOOP
    for rate in rates:
        done = voice.session.peek(STATE + 5) or 0
        voice.seek_rate(rate, done | loop)
        voice.block()
        hit = hit or bool(voice.session.stores)
    return hit


@pytest.mark.parametrize("name", EDGES)
def test_no_word_outside_the_piece_is_read(linked, name):
    cursor, rates = EDGES[name]
    planes = noise()
    inside = range(cursor.start // 2, (cursor.end + 1) // 2)
    for plane in (0, 1):
        # the control: the watchpoint fires for the piece's own words
        assert reads_of(linked, cursor, rates, planes, plane, inside)
        for words in (
            range(inside.start - 8, inside.start),
            range(inside.stop, inside.stop + 8),
        ):
            assert not reads_of(linked, cursor, rates, planes, plane, words), words


@pytest.mark.parametrize("direction", [1, -1], ids=["forward", "reverse"])
@pytest.mark.parametrize("length", [2, 5, 31, 32, 101])
def test_a_looped_note_leaves_the_original_pitch(linked, direction, length):
    index = 100 + (length - 1 if direction < 0 else 0)
    cursor = Cursor(100, 100 + length, index, 0, 0, LOOP)
    run(linked, cursor, [direction * r for r in (ONE, 66000, 66000, ONE)])


def test_the_pair_decimator_over_full_scale(linked):
    """Both planes of one call against the model, with inputs as large as the reads can make them (they saturate)."""
    rng = np.random.default_rng(2)
    big = int(1.25 * 2**30)
    frames = rng.integers(-big, big, (87, 2))
    frames[20:44] = big * np.sign(np.sin(np.arange(24) * np.pi / 2 + 0.1))[:, None]
    voice = Voice(linked, noise(), Cursor(0, FRAMES, 0, 0, 0))
    work = EXTERNS["_dk_fine_work"]
    for i, word in enumerate(frames.ravel()):
        voice.session.poke(work + i, int(word) & 0xFFFFFFFF)
    registers = {**REGS, "I1": 4 * work, "I2": OUT, "I3": RIGHT}
    result = voice.session.call(
        "_dk_halfband_pair", registers, max_steps=3000, read_regs=("MODE1",)
    )
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    assert result["regs"]["MODE1"] == CONSTS["MODE1"]  # SIMD off again
    want = ref.decimate(frames[:86].astype(np.int64))
    got = [[voice.session.peek(a + i) for i in range(32)] for a in (OUT, RIGHT)]
    assert got == [w.view(np.uint32).tolist() for w in want]


def reader_cases():
    """The table of block read rules that every sample reader is held to (sdk/tests/sample/reader_cases.txt)."""
    path = REPO_ROOT / "sdk" / "tests" / "sample" / "reader_cases.txt"
    for line in path.read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        head, ends, places = (part.split() for part in line.split("|"))
        name, length, start, end, loop, direction, rate, first = head
        yield pytest.param(
            (int(length), int(start), int(end), None if loop == "-" else int(loop)),
            (int(float(rate) * ONE) * (-1 if direction == "r" else 1)),
            int(float(first) * ONE),
            None if ends == ["on"] else int(ends[0]),
            {int(n): float(at) for n, at in (p.split(":") for p in places)},
            id=name,
        )


@pytest.mark.parametrize("piece,rate,first,ends,places", list(reader_cases()))
def test_the_readers_keep_the_shared_rules(linked, piece, rate, first, ends, places):
    """On a ramp a value tells the places it was read between. A loop that begins after its piece is the fine reader's, which reads
    exact frames at the sample's own pitch only; the linear reader takes the others."""
    length, start, end, loop = piece
    own = loop is not None and loop != start
    if own and (abs(rate) != ONE or first % ONE):
        pytest.skip("between frames the fine reader is not a linear reader")
    cursor = Cursor(
        start, end, first >> 16, first % ONE, rate, LOOP if loop is not None else 0
    )
    ramp = np.arange(length, dtype=np.int16)
    voice = Voice(linked, [ramp, ramp], cursor)
    if own:
        voice.session.poke(STATE + 52, loop)  # DK_SAMPLE_FINE_LOOP
    got, words, _ = voice.block("_fine_h" if own else "_linear_h")
    heard = np.array(got[0], np.uint32).view(np.float32) * 32768
    sounds = 32 if ends is None else ends
    assert not heard[sounds:].any()
    for n, at in places.items():
        if n == 32:
            assert words[2] * ONE + words[3] == int(at * ONE)
        else:
            # the value between a place's two frames: past END - 1 lies LOOP in a forward loop, else the last frame again
            frame, part = int(at), at - int(at)
            back = loop if loop is not None and rate > 0 else end - 1
            after = frame + 1 if frame + 1 < end else back
            assert heard[n] == frame + (after - frame) * part, f"output {n}"
    assert bool(words[5] & 1) == (ends is not None)
