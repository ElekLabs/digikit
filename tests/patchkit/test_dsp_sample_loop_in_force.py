"""The SHARC form of the rule of the fade in force (sdk/dsp/sample/loop_fade.inc) against the table of <dk/peer/loop_in_force.h>."""

import pytest
from support.paths import REPO_ROOT

from tools.patchkit import pk_sharc, pk_toolchains

pytestmark = pytest.mark.integration

BASE = 0xB90000
STATE, CURSOR = 0x08020000, 0x08020100  # word addresses
CASES = REPO_ROOT / "sdk" / "tests" / "sample" / "loop_in_force_cases.txt"
LOOP = 2  # the done word's loop bit
CONSTS = {f"L{n}": 0 for n in range(8)} | {"M5": 0, "M6": 1}


@pytest.fixture(scope="module")
def linked():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = pk_sharc.expand_includes(
        '#include "dsp/sample/loop_fade.inc"', [REPO_ROOT / "sdk"]
    )
    return pk_sharc.build(text, BASE, {})[1]


def cases():
    for line in CASES.read_text().splitlines():
        if line and not line.startswith("#"):
            name, now = line.split("|")[0].split(None, 1)
            rest = [part.split() for part in line.split("|")[1:]]
            yield pytest.param([int(v) for v in now.split()], *rest, id=name)


@pytest.mark.parametrize("now,asked,block,want", cases())
def test_the_rule_gives_the_fade_in_force_of_the_table(linked, now, asked, block, want):
    first, end, fade = map(int, asked)
    frames, reverse, index = map(int, block[:3])
    rate = int(float(block[3]) * 65536)
    session = pk_sharc.CallSession([linked], 0xB9F000)
    step = 0x7FFFFFFF // now[2] if now[2] else 0
    for n, word in enumerate((first, fade, *now, step)):
        session.poke(STATE + n, word)
    session.poke(CURSOR + 2, index)
    regs = dict(CONSTS, I4=4 * STATE, I1=4 * CURSOR)
    regs.update(R0=first, R1=fade, R12=0, R6=end, R9=frames, R2=LOOP)
    regs.update(R14=(-rate if reverse else rate) & 0xFFFFFFFF, R15=int(now[1] != 0))
    result = session.call(
        "_dk_loop_fade_take", regs, max_steps=1000, read_regs=("R0", "R1")
    )
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    assert (result["regs"]["R0"], result["regs"]["R1"]) == (first, int(want[0]))
