"""The DSP adapter reads each parameter of a voice from the place the row names (row word 14): the other half of
services/machines/tests/collection.rs, over the same cases (services/machines/tests/voice_places_cases.txt)."""

import pytest
import support.dsp_voice_rig as dv
import support.machine_rig as mr
from support.paths import REPO_ROOT

from tools.patchkit import pk_toolchains

pytestmark = pytest.mark.integration

CASES = REPO_ROOT / "services" / "machines" / "tests" / "voice_places_cases.txt"
MIRROR_BASE = 25  # the parameter table index of knob 0: a sound word's halfword among the track's knob halfwords is word - 25
LEVEL_WORD_100 = 0x6400


def cases():
    for line in CASES.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        head, words = (part.split() for part in line.split("|"))
        yield pytest.param(
            head[0],
            int(head[3], 16),
            [int(w) for w in words],
            id=f"{head[0]}-{head[1]}-{head[2]}",
        )


def rig(device):
    if pk_toolchains.selache_dir() is None:
        pytest.fail("assembled adapter checks require selache")
    return mr.MachineRig("digikit/shot", device, track=1)


def knob_halfword(r, offset):
    frame = r.spec.frame
    return (
        frame.base + frame.stride * (r.track if r.device == "dt2" else r.voice) + offset
    )


@pytest.mark.parametrize("device,places,words", list(cases()))
def test_the_voice_receives_every_parameter_at_its_own_index(device, places, words):
    r = rig(device)
    table = dv.nw(dv.TABLE)
    for knob in range(8):  # no declared range: the values come through as they are
        r.sess.poke(table + 2 + knob, 0)
    r.sess.poke(table + 14, places)
    values = [0x111 * (i + 1) for i in range(len(words))]
    for word, value in zip(words, values, strict=True):
        r.hw(knob_halfword(r, word - MIRROR_BASE), value)
    r.trigger()
    for _ in range(2):  # the Digitone II starts a note one block after its trigger
        r.block()
    params = dv.nw(r.built.data["_dv_call_params"])
    got = [r.sess.peek(params + i) or 0 for i in range(8)]
    assert got == values + [0] * (8 - len(values))


@pytest.mark.parametrize(
    "declared", [False, True], ids=["level-knob-free", "parameter-on-knob-7"]
)
def test_the_level_on_the_digitakt_is_fixed_only_under_a_parameter_on_knob_7(declared):
    """A machine with a parameter on knob 7 declares that knob's range: its tracks get the level of 100. SHOT keeps the level:
    its LOOP and XFD are words of the sound, and the track's level stays what the user set."""
    r = rig("dt2")
    table = dv.nw(dv.TABLE)
    r.sess.poke(table + 2 + 7, 0x7F00 << 16 if declared else 0)
    level = knob_halfword(r, 9)  # knob 7
    r.hw(level, 0x1234)
    r.sess.poke(dv.nw(r.built.data["_dv_mask"]), 1 << min(r.spec.machine_type, 31))
    regs = {
        "R12": r.track,
        "R8": 0,
        "L4": 0,
        "M5": 0,
        "M6": 1,
        "I6": dv.STACK,
        "I7": dv.STACK,
    }
    result = r.sess.call("_dv_unpack_run", regs, max_steps=2000)
    assert result["halt"]["reason"] == "breakpoint", result["halt"]
    word = r.sess.peek(dv.nw(dv.FRAME) + level // 2)
    assert (word >> 16 * (level % 2)) & 0xFFFF == (
        LEVEL_WORD_100 if declared else 0x1234
    )
