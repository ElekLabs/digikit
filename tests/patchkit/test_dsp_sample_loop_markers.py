"""The SHARC form of the rule of the markers in force (sdk/dsp/sample/loop_markers.inc) against the table of <dk/peer/loop_markers_in_force.h>."""

import pytest
from support.paths import REPO_ROOT

from tools.patchkit import pk_sharc, pk_toolchains

pytestmark = pytest.mark.integration

BASE = 0xB90000
STATE = 0x08020000  # word address
CASES = REPO_ROOT / "sdk" / "tests" / "sample" / "loop_markers_in_force_cases.txt"
CONSTS = {f"L{n}": 0 for n in range(8)} | {"M5": 0, "M6": 1}


@pytest.fixture(scope="module")
def linked():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = pk_sharc.expand_includes(
        '#include "dsp/sample/loop_markers.inc"', [REPO_ROOT / "sdk"]
    )
    return pk_sharc.build(text, BASE, {})[1]


def cases():
    for line in CASES.read_text().splitlines():
        if line and not line.startswith("#"):
            name, now = line.split("|")[0].split(None, 1)
            rest = [part.split() for part in line.split("|")[1:]]
            yield pytest.param([int(v) for v in now.split()], *rest, id=name)


@pytest.mark.parametrize("now,asked,block,want", cases())
def test_the_rule_gives_the_markers_in_force_of_the_table(
    linked, now, asked, block, want
):
    first, end, fade = map(int, asked)
    sounding, frames, reverse, index = map(int, block[:4])
    session = pk_sharc.CallSession([linked], 0xB9F000)
    for n, word in enumerate(now):
        session.poke(STATE + n, word)
    regs = dict(CONSTS, I0=4 * STATE, R0=first, R1=end, R2=fade, R3=sounding)
    regs.update(R6=index, R9=frames, R14=int(float(block[4]) * 65536), R15=reverse)
    result = session.call(
        "_dk_loop_markers_take",
        regs,
        max_steps=1000,
        read_regs=("R0", "R1", "R2", "R4"),
    )
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    got = [result["regs"][name] for name in ("R0", "R1", "R2", "R4")]
    assert got == [int(v) for v in want]
