"""The SHARC form of the loop rule (sdk/dsp/sample/loop_piece.inc) against the table of <dk/sample/loop_piece.h>."""

import pytest
from support.paths import REPO_ROOT

from tools.patchkit import pk_sharc, pk_toolchains

pytestmark = pytest.mark.integration

BASE = 0xB90000
CASES = REPO_ROOT / "sdk" / "tests" / "sample" / "loop_piece_cases.txt"


@pytest.fixture(scope="module")
def linked():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = pk_sharc.expand_includes(
        '#include "dsp/sample/loop_piece.inc"', [REPO_ROOT / "sdk"]
    )
    return pk_sharc.build(text, BASE, {})[1]


def cases():
    rows = [line.split() for line in CASES.read_text().splitlines()]
    return [[int(v) for v in row] for row in rows if row and row[0] != "#"]


@pytest.mark.parametrize("case", cases(), ids=lambda c: "-".join(map(str, c[:7])))
def test_the_rule_gives_the_loop_and_fade_of_the_table(linked, case):
    start, end, loop, frames, least, amount, reverse, first, _, fade = case[:10]
    session = pk_sharc.CallSession([linked], 0xB9F000)
    regs = {"R0": frames, "R2": start, "R3": end, "R4": loop}
    regs.update(R5=amount, R6=reverse, R8=least)
    result = session.call("_dk_loop_piece", regs, max_steps=200, read_regs=())
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    assert (result["regs"]["R4"], result["regs"]["R5"]) == (first, fade)
