"""The mixer of a loop's fade (sdk/dsp/sample/loop_mix.inc) on the concrete core against a model: frames and cost."""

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
CONSTS = {"M5": 0, "M6": 1, "MODE1": 0x1011800, "I6": 4 * DATA, "I7": 4 * DATA}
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


def mix(linked, routine, planes, weights):
    """Run `routine` over `planes` (out L, in L, out R, in R): (mixed L, mixed R, instructions)."""
    frames = len(planes[0])
    session = pk_sharc.CallSession([linked], 0xB9F000)
    for plane, base in zip(planes, (OUT_L, IN_L, OUT_R, IN_R), strict=True):
        for i, word in enumerate(np.frombuffer(plane.astype("<i2"), "<u4")):
            session.poke(base + i, int(word))
    regs = dict(CONSTS, R15=frames // 2, R14=32767)
    for n, base in enumerate((OUT_L, IN_L, OUT_R, IN_R, MIX_L, MIX_R)):
        regs[f"I{n}"] = 4 * base
    for name, value in weights.items():
        regs[name] = value & 0xFFFFFFFF
    result = session.call(routine, regs, max_steps=20000, read_regs=("MODE1",))
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    assert result["regs"]["MODE1"] == CONSTS["MODE1"]
    got = []
    for base in (MIX_L, MIX_R):
        words = [session.peek(base + i) for i in range(frames // 2)]
        got.append(np.frombuffer(np.array(words, "<u4").tobytes(), "<i2").astype(int))
    return got[0], got[1], result["instructions"]


@pytest.mark.parametrize("frames", [2, 128])
def test_equal_gain(linked, frames):
    planes = [noise(frames, seed) for seed in range(4)]
    step = Q31 // (frames + 1)
    weights = {"R8": step, "S8": 2 * step, "R9": 2 * step, "S9": 2 * step}
    left, right, _ = mix(linked, "_dk_loop_mix_gain", planes, weights)
    for got, out, in_ in ((left, *planes[0:2]), (right, *planes[2:4])):
        want = [
            out[i] + rounded(2 * int(in_[i] - out[i]) * (step * (i + 1)))
            for i in range(frames)
        ]
        assert got.tolist() == want


@pytest.mark.parametrize("frames", [2, 128])
def test_power_clips_at_full_scale(linked, frames):
    planes = [noise(frames, seed) for seed in range(4)]
    planes[0][:2] = planes[1][:2] = 32767
    a, b = int(0.707 * Q31), int(0.707 * Q31)
    weights = {name: 0 for name in ("R9", "R10", "R12", "R13")}
    weights |= {"S" + name[1:]: 0 for name in list(weights)}
    weights |= {"R8": a, "S8": a, "R11": b, "S11": b, "S14": 32767}
    left, right, _ = mix(linked, "_dk_loop_mix_power", planes, weights)
    for got, out, in_ in ((left, *planes[0:2]), (right, *planes[2:4])):
        want = [
            max(-32767, min(32767, rounded(2 * (int(out[i]) * a + int(in_[i]) * b))))
            for i in range(frames)
        ]
        assert got.tolist() == want


@pytest.mark.parametrize(
    "routine,a_pair", [("_dk_loop_mix_gain", 13), ("_dk_loop_mix_power", 18)]
)
def test_cost(linked, routine, a_pair):
    counts = []
    for frames in (64, 128):
        planes = [noise(frames, seed) for seed in range(4)]
        names = ("8", "9", "10", "11", "12", "13")
        weights = {kind + n: 0 for kind in "RS" for n in names}
        counts.append(mix(linked, routine, planes, weights)[2])
    assert counts[1] - counts[0] == 32 * a_pair
    print(routine, counts)
