"""The turn and ending rules of SHOT against tests/turn_ending_cases.txt: the model (shot_model.py) and the assembled SHARC form
(src/voice/dsp/turn.inc, ending.inc). The peer form is tests/turn-ending-host.c."""

import pytest
import shot_model as model
from support.paths import REPO_ROOT

from tools.patchkit import pk_sharc, pk_toolchains

SHOT = REPO_ROOT / "modules" / "machine" / "digikit" / "shot"
CASES = SHOT / "tests" / "turn_ending_cases.txt"
BASE = 0xB90000
CONSTS = {f"L{n}": 0 for n in range(8)} | {"M5": 0, "M6": 1}


def cases(kind):
    for line in CASES.read_text().splitlines():
        if line.startswith(kind + " "):
            head, given, want = (part.split() for part in line.split("|"))
            yield pytest.param(
                [int(v) for v in given], [int(v) for v in want], id=head[1]
            )


@pytest.mark.parametrize("given,want", cases("turn"))
def test_the_model_turns_as_the_table_says(given, want):
    play, *rest = given
    assert list(model.turn(model.play_of(play), *rest)) == want


@pytest.mark.parametrize("given,want", cases("ends"))
def test_the_model_ends_a_one_shot_as_the_table_says(given, want):
    play, *rest = given
    assert [int(model.ends(play == 0, *rest))] == want


@pytest.fixture(scope="module")
def linked():
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled kernel checks require selache")
    text = pk_sharc.expand_includes(
        '#include "voice/dsp/play.inc"\n'
        '#include "voice/dsp/turn.inc"\n'
        '#include "voice/dsp/ending.inc"',
        [REPO_ROOT / "sdk", SHOT / "src"],
    )
    return pk_sharc.build(text, BASE, {})[1]


def call(linked, symbol, regs, read):
    session = pk_sharc.CallSession([linked], 0xB9F000)
    result = session.call(symbol, CONSTS | regs, max_steps=1000, read_regs=read)
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    return [result["regs"][name] for name in read]


# the assembly holds a mode as 0 .. 3 and the loop points beside it
POINTS = {6: (1, 1), 7: (2, 1)}


@pytest.mark.integration
@pytest.mark.parametrize("given,want", cases("turn"))
def test_the_sharc_voice_turns_as_the_table_says(linked, given, want):
    play, playing, done, ending, fading = given
    mode, points = call(linked, "_shot_play_of", {"R3": play << 8}, ("R3", "R1"))
    held, held_points = POINTS.get(playing, (playing, 0))
    regs = dict(
        R3=mode, R1=points, R5=held, R6=held_points, R7=done, R8=ending, R9=fading
    )
    got_mode, got_points, leaves = call(linked, "_shot_turn", regs, ("R3", "R1", "R4"))
    assert (got_mode, got_points) == POINTS.get(want[0], (want[0], 0))
    assert leaves == want[1]


@pytest.mark.integration
@pytest.mark.parametrize("given,want", cases("ends"))
def test_the_sharc_voice_ends_a_one_shot_as_the_table_says(linked, given, want):
    play, index, lo, hi, last, travel = given
    regs = dict(R1=play, R4=index, R2=lo, R3=hi, R5=last, R12=travel)
    assert call(linked, "_shot_ends", regs, ("R6",)) == want
