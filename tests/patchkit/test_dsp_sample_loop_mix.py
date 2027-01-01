"""The mixers of a loop's fade (sdk/dsp/sample/loop_mix.inc) on the concrete core against a model: samples and cost."""

import numpy as np
import pytest
from support.paths import REPO_ROOT

from tools.patchkit import pk_sharc, pk_toolchains

pytestmark = pytest.mark.integration

BASE = 0xB90000
DATA = 0x08020000
# word addresses: the planes that go out and come in, and the mixed frames
OUT_L, IN_L, OUT_R, IN_R, MIX_L, MIX_R = (DATA + 0x400 * n for n in range(6))
Q31 = 1 << 31
CONSTS = {"M4": 2, "M5": 0, "M6": 1, "MODE1": 0x1011800, "I6": 4 * DATA, "I7": 4 * DATA}
CONSTS.update({f"L{n}": 0 for n in range(8)})


@pytest.fixture(scope="module")
def linked():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = pk_sharc.expand_includes(
        '#include "dsp/sample/loop_mix.inc"', [REPO_ROOT / "sdk"]
    )
    return pk_sharc.build(text, BASE, {})[1]


def rounded(q63):
    """The high word of a fractional sum, rounded to nearest, ties to even."""
    q, rest = divmod(q63, 1 << 32)
    return q + (rest > 1 << 31 or (rest == 1 << 31 and q & 1))


def noise(frames, seed):
    return np.random.default_rng(seed).integers(-32768, 32768, frames).astype(int)


UNTOUCHED = 0x7ABC


def mix(linked, routine, planes, weights, down=False):
    """Run `routine` over `planes` (out L, in L, out R, in R): (mixed L, mixed R, instructions). The mixed frames and the
    two behind them start as UNTOUCHED; `down` goes from the last frame to the first."""
    frames = len(planes[0])
    session = pk_sharc.CallSession([linked], 0xB9F000)
    for plane, base in zip(planes, (OUT_L, IN_L, OUT_R, IN_R), strict=True):
        whole = np.resize(plane.astype("<i2"), frames + frames % 2)
        for i, word in enumerate(np.frombuffer(whole.tobytes(), "<u4")):
            session.poke(base + i, int(word))
    words_out = frames // 2 + 1
    for base in (MIX_L, MIX_R):
        for i in range(words_out):
            session.poke(base + i, UNTOUCHED * 0x10001)
    regs = dict(CONSTS, R15=frames, M4=-2 & 0xFFFFFFFF if down else 2)
    first = 2 * (frames - 2) if down else 0  # the lower frame of the first pair
    for n, base in enumerate((OUT_L, IN_L, OUT_R, IN_R, MIX_L, MIX_R)):
        regs[f"I{n}"] = 4 * base + first
    for name, value in weights.items():
        regs[name] = value & 0xFFFFFFFF
    result = session.call(routine, regs, max_steps=20000, read_regs=("MODE1",))
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    assert result["regs"]["MODE1"] == CONSTS["MODE1"]
    got = []
    for base in (MIX_L, MIX_R):
        words = [session.peek(base + i) for i in range(words_out)]
        halves = np.frombuffer(np.array(words, "<u4").tobytes(), "<i2").astype(int)
        assert set(halves[frames:].tolist()) == {UNTOUCHED}
        got.append(halves[:frames])
    return got[0], got[1], result["instructions"]


@pytest.mark.parametrize("down", [False, True])
@pytest.mark.parametrize("frames", [1, 2, 3, 127, 128])
def test_frames_are_mixed_at_half_scale_and_never_clip(linked, frames, down):
    # an odd count has its last frame alone
    planes = [noise(frames, seed) for seed in range(4)]
    planes[0][:2] = planes[1][:2] = 32767
    # PEx takes the lower frame of a pair, PEy the upper, each with its own weights
    x = int(0.707 * Q31), int(0.707 * Q31)
    y = int(0.6 * Q31), int(0.8 * Q31)
    weights = {kind + n: 0 for kind in "RS" for n in ("9", "10", "12", "13")}
    weights |= {"R8": x[0], "R11": x[1], "S8": y[0], "S11": y[1]}
    left, right, _ = mix(linked, "_dk_loop_mix_frames", planes, weights, down)
    for got, out, in_ in ((left, *planes[0:2]), (right, *planes[2:4])):
        want = []
        for i in range(frames):
            a, b = x if i % 2 == (frames % 2 if down else 0) else y
            want.append(rounded(2 * (int(out[i]) * a + int(in_[i]) * b)) >> 1)
        assert got.tolist() == want


def test_frames_cost(linked):
    counts = []
    for frames in (64, 128):
        planes = [noise(frames, seed) for seed in range(4)]
        names = ("8", "9", "10", "11", "12", "13")
        weights = {kind + n: 0 for kind in "RS" for n in names}
        counts.append(mix(linked, "_dk_loop_mix_frames", planes, weights)[2])
    assert counts[1] - counts[0] == 32 * 18


def test_reads(linked):
    outputs = 32
    rng = np.random.default_rng(5)
    out, in_ = (rng.integers(-(2**30), 2**30, (2 * outputs, 2)) for _ in range(2))
    session = pk_sharc.CallSession([linked], 0xB9F000)
    for words, base in ((out, OUT_L), (in_, IN_L)):
        for i, word in enumerate(words.ravel()):
            session.poke(base + i, int(word) & 0xFFFFFFFF)
    a, b, step = 0x7000_0001, 0x1000_0003, 0x0123_4567  # no ties to round
    regs = dict(CONSTS, R15=outputs, I0=OUT_L, I1=IN_L)
    regs.update(R8=a, R9=-step & 0xFFFFFFFF, R10=0, R11=b, R12=step, R13=0)
    result = session.call(
        "_dk_loop_mix_reads", regs, max_steps=2000, read_regs=("MODE1",)
    )
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    assert result["regs"]["MODE1"] == CONSTS["MODE1"]
    want = [
        rounded(
            2
            * (
                int(out[n, c]) * (a - n // 2 * step)
                + int(in_[n, c]) * (b + n // 2 * step)
            )
        )
        & 0xFFFFFFFF
        for n in range(2 * outputs)
        for c in range(2)
    ]
    assert [session.peek(OUT_L + i) for i in range(4 * outputs)] == want
    print("reads", result["instructions"])
