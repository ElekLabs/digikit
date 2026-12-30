"""The fine reader's first kernel against its model: the in-range block, stereo and mono, at several rates."""

import numpy as np
import pytest
from support.paths import REPO_ROOT

from tools.patchkit import dsp_fine_ref as ref
from tools.patchkit import dsp_ref, pk_sharc, pk_toolchains, reader_table

pytestmark = pytest.mark.integration

BASE = 0xB90000
SRC = 0x10001000
OUT = 0x08020000
RIGHT = OUT + 0x100
STATE = OUT + 0x200
SOURCES = STATE + 0x10
OUTPUTS = STATE + 0x20
HISTORY = OUT + 0x300
STACK = OUT + 0x500
TABLE = 0x08021000  # where the test puts the include's .VAR data
SCRATCH = TABLE + 0x800
HB_TABLE = SCRATCH + 0x100
HB_STATE = HB_TABLE + 0x10
EXTERNS = {
    "_dk_sinc6_table": TABLE,
    "_dk_fine_scratch": SCRATCH,
    "_dk_fine_halfband_state": HB_STATE,
    "_dk_halfband_c1": HB_TABLE,
}
FRAMES = 1200
GAP = 0x10000
SAVED = {f"R{n}": 0x7000 + n for n in (3, 5, 6, 7, 9, 10, 11, 13, 14, 15)}
SAVED.update({f"I{n}": OUT + 0x600 + 16 * n for n in (0, 1, 2, 3, 5)})
SAVED.update({"M1": 11, "M2": 12, "M3": 13, "B3": OUT + 0x650})
# MODE1 as the firmware start-up sets it: CBUFEN, which the half-band ring needs.
CONSTS = {"M0": 0, "M5": 0, "M6": 1, "M7": 0xFFFFFFFF, "M14": 1, "MODE1": 0x1011800}
CONSTS.update({f"L{n}": 0 for n in range(8)})
REGS = {**SAVED, **CONSTS, "I6": 4 * STACK, "I7": 4 * STACK}
RATES = [65536, 32769, 1, 4096, 131072, 196419, 1 << 20, -65536, -100003]


def build():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = "\n".join(
        [
            "#define DK_BLOCK 32",
            '#include "dsp/contract/call.inc"',
            '#include "dsp/filter/halfband.inc"',
            '#include "dsp/sample/pcm16_stereo_fine.inc"',
            ".SECTION/PM seg_pmco;",
            ".GLOBAL _fine_h;",
            "_fine_h:",
            f"R4 = {SOURCES};",
            f"R8 = {OUTPUTS};",
            f"R12 = {STATE};",
            "DK_CALL(_dk_sample_pcm16_stereo_fine, _fine_after);",
            "RTS;",
        ]
    )
    source = pk_sharc.expand_includes(text, [REPO_ROOT / "sdk"])
    return pk_sharc.build(source, BASE, EXTERNS)[1]


def constants():
    """The words of the two tables the routine reads."""
    rows = (reader_table.rows() & 0xFFFFFFFF).ravel()
    halfband = np.asarray(dsp_ref.HALFBAND_C, np.float32).view(np.uint32)
    words = {TABLE + i: int(w) for i, w in enumerate(rows)}
    words.update({HB_TABLE + i: int(w) for i, w in enumerate(halfband)})
    return words


@pytest.fixture(scope="module")
def linked():
    return build()


def planes():
    rng = np.random.default_rng(1)
    return [rng.integers(-32768, 32768, FRAMES).astype(np.int16) for _ in range(2)]


def packed(plane, base):
    words = np.frombuffer(np.asarray(plane, dtype="<i2").tobytes(), dtype="<u4")
    return {base + i: int(w) for i, w in enumerate(words)}


def run_blocks(linked, rate, mono, blocks=3):
    """Outputs, cursor and instruction counts of `blocks` calls on one core, and the model's."""
    left, right = planes()
    if mono:
        right = left
    start = 700 if rate < 0 else 100
    session = pk_sharc.CallSession([linked], 0xB9F000)
    bases = [SRC, SRC if mono else SRC + GAP]
    memory = {**constants(), **packed(left, bases[0]), **packed(right, bases[1])}
    memory.update(
        dict(
            zip(
                range(STATE, STATE + 7),
                [0, FRAMES, start, 0, rate & 0xFFFFFFFF, 0, HISTORY],
                strict=True,
            )
        )
    )
    memory.update({SOURCES: bases[0], SOURCES + 1: bases[1]})
    memory.update({OUTPUTS: OUT, OUTPUTS + 1: RIGHT})
    memory.update({HISTORY + i: 0 for i in range(64)})
    for address, word in memory.items():
        session.poke(address, word)
    got, want, counts = [], [], []
    state = [(start, 0, np.zeros(32, np.float32)) for _ in range(2)]
    for _ in range(blocks):
        result = session.call("_fine_h", REGS, max_steps=20000, read_regs=tuple(REGS))
        assert result["halt"]["reason"] == "breakpoint", result["halt"]
        assert {name: result["regs"][name] for name in REGS} == REGS
        counts.append(result["instructions"])
        got.append([[session.peek(a + i) for i in range(32)] for a in (OUT, RIGHT)])
        block = []
        for channel, source in enumerate((left, right)):
            index, fraction, ring = state[channel]
            out, index, fraction, ring = ref.fine_block(
                source, index, fraction, rate, ring
            )
            state[channel] = (index, fraction, ring)
            block.append(out.view(np.uint32).tolist())
        want.append(block)
        assert session.peek(STATE + 2) == state[0][0] & 0xFFFFFFFF
        assert session.peek(STATE + 3) == state[0][1]
    return got, want, counts


@pytest.mark.parametrize("rate", RATES)
@pytest.mark.parametrize("mono", [False, True], ids=["stereo", "mono"])
def test_in_range_block_equals_the_model(linked, rate, mono):
    # Rates above 4 frames per output leave the source within three blocks.
    blocks = 1 if abs(rate) > 4 * 65536 else 3
    got, want, _ = run_blocks(linked, rate, mono, blocks)
    assert got == want
