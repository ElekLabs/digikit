"""Pins of the shot sound checks: a float32 Python model that follows the reader's own steps gives the same numbers as the routine. They guard against
an accidental change of those numbers and are no proof that they are right (tests/support/loop_signal.py and the attack test judge that).

    uv run python -m tools.devtools.rig_refs modules/machine/digikit/shot [--check]

Run through tools/devtools/rig_refs.py. Changing a table is a re-pin."""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

import numpy as np

from tools.devtools.rig_refs import write, write_bytes

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]


def rig_devices() -> tuple[list[str], list[str]]:
    """The rig's devices (a SHARC DSP) from devices/*.toml, and those among them whose adapter renders a track on an even voice and copies it to the odd one
    (`[adapter.machine] pair = "copy-even"`: a left and a right channel, no trig edge block); the others render the left channel only, after a silent trig edge block."""
    found: dict[str, bool] = {}
    for f in sorted((ROOT / "devices").glob("*.toml")):
        d = tomllib.loads(f.read_text())
        if d.get("capabilities", {}).get("dsp") == "sharc":
            found[d["device"]["short"]] = d["adapter"]["machine"]["pair"] == "copy-even"
    paired = [k for k, v in found.items() if v]
    return paired + [k for k in found if k not in paired], paired


ALL, PAIRED = rig_devices()


def generate(check: bool) -> None:
    """The tables and PCM files of the shot machine: the model's output (`shot_model.model`) for the scenarios of the retired Python test, with the rig's own
    cursor rate where the test took the model's rate from the rig."""
    sys.path.insert(0, str(HERE))
    import shot_model as t  # type: ignore[import-not-found]

    ref = HERE / "dsp/ref"
    n = t.FRAMES
    w = t.word_of
    defaults = {"start": 0, "end": 0x7F00, "play": t.FWD}

    def table(fname: str, arr) -> None:
        write(ref / f"{fname}.f32", arr, check)

    def pcm_file(fname: str, left: np.ndarray, right: np.ndarray) -> None:
        data = np.concatenate([left, right]).astype("<i2").tobytes()
        write_bytes(ref / f"{fname}.i16", data, check)

    def pair(fname: str, left: np.ndarray, right: np.ndarray) -> None:
        table(f"{fname}-l", left)
        table(f"{fname}-r", right)

    def tag_of(name: str) -> str:
        return re.sub(r"[^a-z0-9]+", "-", name.lower().replace("+", "p")).strip("-")

    pcm_file("pcm-1-2", t.LEFT, t.RIGHT)
    pcm_file("pcm-3-4", t.pcm(3), t.pcm(4))
    sine = t.sine_plane(1600, 160)
    pcm_file("sine-plane", sine, sine)

    def playback(name, note=60, blocks=8, shot_kw=None, **params) -> None:
        s = t.Shot(PAIRED[0], **(shot_kw or {}))
        gl, gr, wl, wr, _ = t.check(s, note=note, blocks=blocks, **params)
        assert np.array_equal(gl, wl) and np.array_equal(gr, wr)
        pair(tag_of(name), wl, wr)

    # default parameters play the whole sample with distinct channels
    for device in ALL:
        s = t.Shot(device)
        gl, gr, wl, wr, _ = t.check(s)
        assert np.array_equal(gl, wl)
        if device in PAIRED:
            pair("default-left-and-right", wl, wr)
    for tag, params in {
        "window": {"start": 40 * 256, "end": 100 * 256},
        "end-only": {"start": 0, "end": 50 * 256},
        "reverse": {"start": 0, "end": 90 * 256, "play": t.REV},
        "reverse-start": {"start": 20 * 256, "end": 127 * 256, "play": t.REV},
    }.items():
        playback(f"start end and play select the frames: {tag}", **params)
    for tag, (note, pitch) in {
        "note+12": (72, 0x4000),
        "note-12": (48, 0x4000),
        "pitch+12": (60, 96 * 256),
        "pitch-12": (60, 32 * 256),
        "note+7,pitch+2.25": (67, 70 * 256),
    }.items():
        playback(
            f"pitch is the note plus the pitch parameter: {tag}",
            note=note,
            pitch=pitch,
        )
    playback(
        "a source rate of 24 kHz scales the cursor", blocks=12, shot_kw={"rate": 24000}
    )
    playback("a mono sample plays centred", shot_kw={"channels": 1})
    playback("another pool entry reads its own record", shot_kw={"index": 3})

    # two SMP values pick two records
    s = t.Shot(PAIRED[0], index=2)
    table("two-records-left-and-right-first", t.model(s.left, 0, n, 65536, False, 8))
    table("two-records-left-and-right-second", t.model(t.pcm(3), 0, n, 65536, False, 8))

    # live parameter changes: the model's schedule
    def live(name, first, first_blocks, later, later_blocks, expect) -> None:
        s = t.Shot(PAIRED[0])
        s.start(params=first)
        ll, lr = s.step(first_blocks)
        gl, gr = s.step(later_blocks, later)
        left, right = np.concatenate([ll, gl]), np.concatenate([lr, gr])
        blocks = first_blocks + later_blocks
        reverse, start, end = expect[0]
        wl = t.model(s.left, start, end, 65536, reverse, blocks, expect)
        wr = t.model(s.right, start, end, 65536, reverse, blocks, expect)
        assert np.array_equal(left, wl) and np.array_equal(right, wr)
        pair(tag_of(name), wl, wr)

    live(
        "a live play flip to reverse turns at the current cursor",
        {},
        3,
        {"play": t.REV},
        8,
        {0: (False, 0, n), 3: (True, 0, n)},
    )
    for mode, tag in ((t.FWD_L, "fwd-loop"), (t.REV_L, "rev-loop")):
        reverse = mode == t.REV_L
        s = t.Shot(PAIRED[0])
        params = {"start": w(40), "end": w(100), "play": mode}
        s.start(params=params)
        left, right = s.step(6)
        step = -65536 if reverse else 65536
        wl, wr = (
            t.model(p, 40, 100, step, reverse, 6, loop=True) for p in (s.left, s.right)
        )
        assert np.array_equal(left, wl) and np.array_equal(right, wr)
        pair(f"loop-{tag}", wl, wr)
    # a live switch from a loop to fwd ends at the end with the ramp
    s = t.Shot(PAIRED[0])
    params = {"start": w(40), "end": w(100), "play": t.FWD_L}
    s.start(params=params)
    ll, lr = s.step(3)
    gl, gr = s.step(3, {"play": t.FWD})
    expect = {0: (False, 40, 100, True), 3: (False, 40, 100, False)}
    wl, wr = (
        t.model(p, 40, 100, 65536, False, 6, expect, loop=True)
        for p in (s.left, s.right)
    )
    assert np.array_equal(np.concatenate([ll, gl]), wl) and np.array_equal(
        np.concatenate([lr, gr]), wr
    )
    pair("loop-to-fwd", wl, wr)
    live(
        "a live end moved behind the cursor ends the voice with the short fade",
        {},
        3,
        {"end": w(50)},
        6,
        {0: (False, 0, n), 3: (False, 0, 50)},
    )
    live(
        "a live end moved above the cursor continues to the new end",
        {"end": w(100)},
        2,
        {"end": 0x7F00},
        6,
        {0: (False, 0, 100), 2: (False, 0, n)},
    )
    live(
        "a live start above the cursor does not change forward play",
        {},
        3,
        {"start": w(150)},
        5,
        {0: (False, 0, n)},
    )
    live(
        "a live start above the cursor counts from the next note in reverse",
        {"play": t.REV},
        2,
        {"start": w(150)},
        3,
        {0: (True, 0, n)},
    )
    live(
        "a live end at or below start in reverse ends the voice with the ramp",
        {"play": t.REV, "start": w(20)},
        2,
        {"start": w(120), "end": w(100)},
        5,
        {0: (True, 20, n), 2: (True, 20, 100)},
    )
    # an END at or before START plays the piece between them (src/shot_piece.h), at least the closest knobs' (2 frames of the 200)
    between = {"start": w(100), "end": w(40)}
    ends = {"start": 0x7F00, "end": 0}
    crossed_cases = (
        ("end before start", between, (40, 100)),
        ("reverse", {**between, "play": t.REV}, (40, 100)),
        ("fwd loop", {**between, "play": t.FWD_L}, (40, 100)),
        ("rev loop", {**between, "play": t.REV_L}, (40, 100)),
        (
            "end one frame after start loops",
            {"start": w(100), "end": w(101), "play": t.FWD_L},
            (100, 102),
        ),
        ("end equal to start", {"start": w(100), "end": w(100)}, (100, 102)),
        ("end one frame before start", {"start": w(101), "end": w(100)}, (100, 102)),
        ("start and end at the very end", {"start": 0x7F00, "end": 0x7F00}, (198, 200)),
        (
            "start and end at the very start loops",
            {"start": 0, "end": 0, "play": t.FWD_L},
            (0, 2),
        ),
        ("start at the very end and end at the very start", ends, (0, 200)),
        ("the whole sample in reverse", {**ends, "play": t.REV}, (0, 200)),
    )
    for tag, params, (a, b) in crossed_cases:
        p = {**defaults, **params}
        assert t.region(p["start"], p["end"], n) == (a, b), tag
        reverse, loop = p["play"] >> 8 <= 1, p["play"] >> 8 in (1, 2)
        slug_tag = "crossed-" + tag.replace(" ", "-")
        step = -65536 if reverse else 65536
        for device in ALL:
            s = t.Shot(device)
            left, right = s.play(60, 8, params)
            wl, wr = (
                t.model(plane, a, b, step, reverse, 8, loop=loop)
                for plane in (s.left, s.right)
            )
            assert np.array_equal(left, wl), (tag, device)
            if device in PAIRED:
                assert np.array_equal(right, wr), (tag, device)
                pair(slug_tag, wl, wr)
    # the shortest is the knobs' closest gap (16 words): 3 frames of 6400, the same output as END turned as close to START as it goes
    tone = t.sine_plane(6400, 64)
    first = int(np.ceil(3216 * 32512 / 6400))
    assert t.region(first, first + 16, 6400) == (3216, 3219)
    table("crossed-length-6400", t.model(tone, 3216, 3219, 65536, False, 2))
    for tag, (start, end) in (
        ("at the closest knob positions", (first, first + 16)),
        ("equal", (first, first)),
        ("crossed by less", (first + 8, first)),
    ):
        assert t.region(start, end, 6400) == (3216, 3219), tag
    # 5080 frames are 2.5 frames of the closest gap: a tie, which the SHARC's FIX rounds to even (2), and the C must too
    first = int(np.ceil(2576 * 32512 / 5080))
    assert t.region(first, first, 5080) == (2576, 2578)
    table("crossed-tie-5080", t.model(tone[:5080], 2576, 2578, 65536, False, 2))
    live(
        "a live crossing behind the cursor ends the voice with the ramp",
        {},
        3,
        {"start": w(60), "end": w(20)},
        5,
        {0: (False, 0, n), 3: (False, 0, 20)},
    )
    live(
        "a live crossing ahead of the cursor plays on to the new end",
        {},
        1,
        {"start": w(150), "end": w(100)},
        6,
        {0: (False, 0, n), 1: (False, 0, 100)},
    )
    # in a loop END sweeps down past START and back: the region shrinks to the shortest and grows on the other side
    s = t.Shot(PAIRED[0])
    params = {"start": w(100), "end": w(140), "play": t.FWD_L}
    sweep = (
        (101, (100, 102)),
        (100, (100, 102)),
        (99, (99, 101)),
        (60, (60, 100)),
        (100, (100, 102)),
        (140, (100, 140)),
    )
    s.start(params=params)
    left, right = s.step(3)
    lefts, rights, expect = [left], [right], {0: (False, 100, 140, True)}
    for k, (end, frames) in enumerate(sweep):
        assert t.region(params["start"], w(end), n) == frames, end
        expect[3 + 2 * k] = (False, *frames, True)
        left, right = s.step(2, {"end": w(end)})
        lefts.append(left)
        rights.append(right)
    blocks = 3 + 2 * len(sweep)
    wl, wr = (
        t.model(plane, 100, 140, 65536, False, blocks, expect, loop=True)
        for plane in (s.left, s.right)
    )
    assert np.array_equal(np.concatenate(lefts), wl) and np.array_equal(
        np.concatenate(rights), wr
    )
    pair("crossed-live-sweep", wl, wr)
    # a loop moved out of its pass: in the block where it goes there the pitch goes up an octave, and the loop is moved back
    # while the fade runs. That waits for the end of the fade, and the reading that fades out keeps its rate. Every block is
    # read the direct way, so that the peer voice has the same values.
    s = t.Shot(PAIRED[0])
    first, second, third = (8, 108), (110, 200), (8, 108)
    s.start(params={"start": w(first[0]), "end": w(first[1]), "play": t.FWD_L})
    parts = [
        s.step(3),
        s.step(1, {"start": w(second[0]), "end": w(second[1])}),
        s.step(1, {"pitch": 0x6000}),
        s.step(4, {"start": w(third[0]), "end": w(third[1])}),
    ]
    octave = t.expected_rate(60, 0x6000)
    wl, wr = (
        t.model(
            plane,
            *first,
            65536,
            False,
            9,
            schedule={
                3: (False, *second, True),
                4: (False, *second, True, octave),
                5: (False, *third, True, octave),
            },
            loop=True,
        )
        for plane in (s.left, s.right)
    )
    gl, gr = (np.concatenate(side) for side in zip(*parts, strict=True))
    assert np.array_equal(gl, wl) and np.array_equal(gr, wr)
    pair("a-loop-moved-again-while-a-fade-runs", wl, wr)
    # an LFO on one edge of a loop, a block at a time, on a ramp sample. Two octaves down, so that the edge moves much faster than the sound
    frames = 1600
    ramp = np.rint(np.linspace(-16000, 16000, frames)).astype(np.int16)
    pcm_file("gen-ramp-1600", ramp, ramp)
    # (PLAY, the edge the LFO moves, its range, the other edge, the blocks of a cycle)
    for mode, edge, lo, hi, other, periods in (
        (t.FWD_L, "end", 8, 120, 64, (75, 24, 8)),
        (
            t.FWD_L,
            "start",
            8,
            100,
            127,
            (75, 24),
        ),
        (t.REV_L, "end", 16, 120, 8, (75, 24)),
        (t.REV_L, "end", 8, 120, 64, (75, 24, 8)),
    ):
        reverse = mode == t.REV_L
        fixed = "start" if edge == "end" else "end"
        for period in periods:
            blocks = min(max(2 * period, 96), 300)
            words = [
                int(
                    (lo + hi) / 2 * 256
                    - (hi - lo) / 2 * 256 * np.cos(2 * np.pi * k / period)
                )
                for k in range(blocks)
            ]
            expect = {}
            for k, word in enumerate(words):
                region = {edge: word, fixed: other * 256}
                expect[k] = (
                    reverse,
                    *t.region(region["start"], region["end"], frames),
                    True,
                )
            _, a, b, _ = expect[0]
            y = t.model(
                ramp,
                a,
                b,
                -16384 if reverse else 16384,
                reverse,
                blocks,
                expect,
                loop=True,
            )
            name = f"lfo-{'rev' if reverse else 'fwd'}-{edge}-{lo}-{hi}-{period}"
            table(name, y)
    # a moving edge at a pitch between frames, where both voices round the rate the same way
    for note, pitch in (
        (67, 0x4000),  # 7 semitones up
        (53, 0x4000),  # 7 semitones down
        (60, 0x4000 + 512),  # three quarters of a semitone up
    ):
        for mode, edge, lo, hi, other in (
            (t.FWD_L, "start", 8, 100, 127),
            (t.REV_L, "end", 16, 120, 8),
        ):
            reverse, blocks, period = mode == t.REV_L, 150, 75
            fixed = "start" if edge == "end" else "end"
            words = [
                int(
                    (lo + hi) / 2 * 256
                    - (hi - lo) / 2 * 256 * np.cos(2 * np.pi * k / period)
                )
                for k in range(blocks)
            ]
            expect = {}
            for k, word in enumerate(words):
                region = {edge: word, fixed: other * 256}
                expect[k] = (
                    reverse,
                    *t.region(region["start"], region["end"], 1600),
                    True,
                )
            _, a, b, _ = expect[0]
            y = t.model(
                sine,
                a,
                b,
                t.expected_rate(note, pitch, reverse=reverse),
                reverse,
                blocks,
                expect,
                loop=True,
            )
            table(f"pitched-{edge}-{note}-{pitch}", y)

    from rig_refs_playback import generate_playback  # type: ignore[import-not-found]

    generate_playback(ref, t, check)
