"""Reference tables of the jrs/xfade sound checks: the output of tests/xfade_model.py.

    uv run python -m tools.devtools.rig_refs modules/machine/jrs/xfade [--check]

The toml (tests/rig/xfade.toml) is written by hand; this writes only the tables it names."""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

from tools.devtools.rig_refs import write

HERE = Path(__file__).resolve().parent

# (table name, START word, END word, XFD word, note, blocks): the cases of xfade.toml that compare with a table.
CASES = [
    ("loop-hard", 6503, 16256, 0, 60, 6),
    ("loop-xfade-quarter", 6503, 16256, 16256, 60, 12),
    ("loop-xfade-half", 6503, 16256, 32512, 60, 12),
    ("loop-xfade-pitched", 6503, 16256, 32512, 67, 12),
]


# REV.L cases, the same region from END - 1 down: (table name, XFD word, note, blocks).
REV_CASES = [
    ("rev-loop-hard", 0, 60, 6),
    ("rev-loop-xfade-half", 32512, 60, 12),
    ("rev-loop-xfade-pitched", 32512, 67, 12),
]


# STRT turned mid-note on the 1600-frame sine of period 160, LEN 32 and XFD 64 (403 frames, X 102): (table name, PLAY word, first STRT unit,
# last STRT unit). The note holds 4 blocks, STRT moves one unit every 2 blocks, then holds 24 blocks (MOVE_BLOCKS in all).
MOVING = [
    ("move-right-fwd", 2 << 8, 32, 48),
    ("move-left-fwd", 2 << 8, 64, 48),
    ("move-right-rev", 1 << 8, 32, 48),
    ("move-left-rev", 1 << 8, 64, 48),
]
MOVE_LEN, MOVE_XFD, MOVE_BLOCKS = 32 << 8, 64 << 8, 60


def moving_words(first: int, last: int) -> list[tuple[int, int, int]]:
    """The (START, LEN, XFD) words of each block of a MOVING case (the steps of its toml case)."""
    d = 1 if last > first else -1
    units = [first] * 4 + [u for u in range(first + d, last + d, d) for _ in range(2)]
    units += [last] * (MOVE_BLOCKS - len(units))
    return [(u << 8, MOVE_LEN, MOVE_XFD) for u in units]


# STRT 0 with LEN 32 (403 frames) in FWD.L and LEN 127 (the whole sample) in REV.L, so that no audio lies outside the loop on the fade-in
# side, on a 1600-frame sine of period 150, which divides neither length: a wrap without a fade jumps. (table name, PLAY word, LEN word,
# XFD word, blocks).
STRT0 = [
    ("strt0-fwd-max", 2 << 8, 32 << 8, 127 << 8, 40),
    ("strt0-fwd-mid", 2 << 8, 32 << 8, 64 << 8, 40),
    ("strt0-rev-max", 1 << 8, 127 << 8, 127 << 8, 120),
    ("strt0-rev-mid", 1 << 8, 127 << 8, 64 << 8, 120),
]
STRT0_PERIOD = 150
WHOLE_BLOCKS = 110  # two wraps of the 1600-frame sample at note 60


# Stretch cases (SPEED not 64) on a 4800-frame sine of period 160 (300 Hz), both channels, 100 ms: a grain is 43 ms. (table name, PLAY
# mode, note, SPEED unit, START word, LEN word, blocks). SPEED unit 64 + v runs the sample's time at 2^(v / 32): 32 is half speed, 96
# double, 0 a quarter, 80 the square root of 2.
STRETCH_FRAMES = 4800
STRETCH = [
    ("stretch-half", 3, 60, 32, 0, 32512, 304),
    ("stretch-double", 3, 60, 96, 0, 32512, 79),
    ("stretch-up-half", 3, 72, 32, 0, 32512, 304),
    ("stretch-loop-quarter", 2, 60, 0, 0, 8128, 200),
    ("stretch-rev-loop", 1, 67, 80, 0, 32512, 130),
]


# The stretch on drums and on a chord (tests/stretch_metrics.py): (table name, plane, PLAY mode, SPEED unit, START word, LEN word, XFD word,
# blocks). The loop [3780, 12756) of the break starts on its kick.
PERCUSSIVE = [
    ("break-double", "break", 3, 96, 0, 32512, 0, 240),
    ("break-slow", "break", 3, 48, 0, 32512, 0, 670),
    ("break-loop", "break", 2, 80, 8192, 19456, 0, 455),
    ("break-loop-start", "break", 2, 80, 0, 19456, 0, 230),
    ("break-rev-loop", "break", 1, 56, 8192, 19456, 16384, 480),
    ("chord-fast", "chord", 3, 80, 0, 32512, 0, 354),
]

# SPEED turned while the break's loop plays (FWD.L over [3780, 12756), a kick at its start): (table name, XFD word, SPEED unit and blocks
# before the turn, SPEED unit and blocks after it, the wraps' splices, the grid's own wraps where it slowed under a splice).
#   speed-down-at-wrap: the grid slows in the 256 samples between the wrap's splice and the wrap. One splice, not a second at the bound.
#   speed-up-at-wrap: the grid speeds up and wraps under a running splice. The wrap is spliced as soon as that one ends.
#   speed-down-in-wrap: the grid slows under the wrap's 1024-sample splice. It wraps with the head, when the kick sounds.
SPEED_TURNS = [
    ("speed-down-at-wrap", 0, 96, 275, 32, 425, 2, 1),
    ("speed-up-at-wrap", 0, 32, 1105, 96, 215, 3, 0),
    ("speed-down-in-wrap", 16384, 96, 255, 32, 545, 2, 1),
]


# Onsets the drum detector does not see (tests/stretch_metrics.py `played`: the model's cursors run through a hit's first 2 ms):
# (table name, plane, PLAY mode, SPEED unit, blocks).
#   pluck-fast: a plucked line whose notes ring over each other. Every note after the first is found and starts within 2 ms.
#   break-rev, break-rev-slow: the break reversed (REV). Every hit's body runs to its cut in one piece, the cut within 2 ms.
#   break-right: the break on the right plane only, the left silent. The hits as on both planes.
#   break-quarter: the break at a quarter of its speed. Every hit once, on time, with its attack.
ONSETS = [
    ("pluck-fast", "pluck", 3, 80, 320),
    ("break-rev", "break", 0, 80, 334),
    ("break-rev-slow", "break", 0, 48, 665),
    ("break-right", "break-right", 3, 96, 240),
    ("break-quarter", "break", 3, 0, 1880),
]


# The onset map (tests/xfade_map.py; the list is written to `_xfade_map` as src/map.c writes it): (table name, plane, PLAY mode,
# [(SPEED unit, blocks)], START word, LEN word, XFD word, the model's options). Every hit plays once, within 2 ms of its time.
#   map-pairs-quarter: a kick 30 ms after a hat and a flam at a quarter of the speed. The head waits for the second hit in silence.
#   map-pairs-fifth: the same a fifth up (note 67): the head's rate has a fraction.
#   map-pairs-rev-slow: the same reversed and slowed.
#   map-pairs-late: the list arrives while the note plays (block 200). The queue starts over from the cursors.
#   map-pairs-cap: the list holds 3 onsets. The detector takes over past the frames it covers.
#   map-break-loop: SPEED turned twice in a loop that starts on a kick. Its entry is an attack by the map.
#   map-break-rev-loop, map-break-double, map-pluck-fast: the detector's cases with the map.
MAPPED = [
    ("map-pairs-quarter", "pairs", 3, [(0, 2000)], 0, 32512, 0, {}),
    ("map-pairs-fifth", "pairs", 3, [(0, 2000)], 0, 32512, 0, {"note": 67}),
    ("map-pairs-rev-slow", "pairs", 0, [(16, 1420)], 0, 32512, 0, {}),
    (
        "map-pairs-late",
        "pairs",
        3,
        [(32, 200), (32, 800)],
        0,
        32512,
        0,
        {"map_from": 200},
    ),
    ("map-pairs-cap", "pairs", 3, [(32, 1000)], 0, 32512, 0, {"cap": 3}),
    (
        "map-break-loop",
        "break",
        2,
        [(80, 200), (32, 400), (110, 150)],
        8192,
        19456,
        0,
        {},
    ),
    ("map-break-rev-loop", "break", 1, [(56, 480)], 8192, 19456, 16384, {}),
    ("map-break-double", "break", 3, [(96, 240)], 0, 32512, 0, {}),
    ("map-pluck-fast", "pluck", 3, [(80, 320)], 0, 32512, 0, {}),
]
MAP_MAGIC = (
    0x5A << 24
)  # a directory word: MAP_MAGIC | generation << 14 | the list's heap word


def map_words(plane, cap=256):
    """A sample's list as the heap holds it: the frames covered, the number of onsets, the onsets."""
    import xfade_map  # type: ignore[import-not-found]

    words, covered = xfade_map.words(plane, cap=cap)
    return [covered, len(words), *words]


def generate(check: bool) -> None:
    sys.path.insert(0, str(HERE))
    import stretch_metrics as sm  # type: ignore[import-not-found]
    import xfade_model as m  # type: ignore[import-not-found]

    out = HERE / "rig/ref"
    if not check:
        out.mkdir(parents=True, exist_ok=True)
        pcm12 = np.concatenate([m.LEFT, m.RIGHT]).astype("<i2")
        (out / "pcm-1-2.i16").write_bytes(pcm12.tobytes())
        sine = m.sine_plane(1600, 160)
        (out / "sine-plane.i16").write_bytes(
            np.concatenate([sine, sine]).astype("<i2").tobytes()
        )
        sine150 = m.sine_plane(1600, STRT0_PERIOD)
        (out / "sine150-plane.i16").write_bytes(
            np.concatenate([sine150, sine150]).astype("<i2").tobytes()
        )
    for name, sw, ew, xw, note, blocks in CASES:
        s, e = m.frames_of(sw), m.frames_of(ew)
        xf = m.xfade_of(xw, s, e)
        rate = m.rate_of(note)
        for side, plane in (("l", m.LEFT), ("r", m.RIGHT)):
            write(
                out / f"{name}-{side}.f32",
                m.loop(plane[: m.FRAMES], s, e, rate, blocks, xf),
                check,
            )

    for name, xw, note, blocks in REV_CASES:
        s, e = m.frames_of(6503), m.frames_of(16256)
        xf = m.xfade_of(xw, s, e, reverse=True)
        rate = m.rate_of(note)
        for side, plane in (("l", m.LEFT), ("r", m.RIGHT)):
            write(
                out / f"{name}-{side}.f32",
                m.loop_rev(plane[: m.FRAMES], s, e, rate, blocks, xf),
                check,
            )

    sine = m.sine_plane(1600, 160)
    # A moving loop is continuous: its largest sample-to-sample step stays within 1.5 times the steady state's (the plain sine at the stock
    # gain, 2 pi / 160 * 16000 / 32768 * G), at the wraps as anywhere else.
    steady = m.max_step(sine[:400] / 32768 * m.STOCK_GAIN)
    for name, play, first, last in MOVING:
        table = m.loop_moving(
            sine, moving_words(first, last), m.rate_of(60), reverse=play == 1 << 8
        )
        top = m.max_step(table[1:])
        assert top <= 1.5 * steady, f"{name}: a step of {top} (steady state {steady})"
        print(f"{name}: max step {top:.5f}, steady state {steady:.5f}")
        write(out / f"{name}.f32", table, check)

    # STRT 0: every wrap fades (the head of the loop fades in), so the largest step stays within 1.5 times the steady state's here too.
    sine150 = m.sine_plane(1600, STRT0_PERIOD)
    steady150 = m.max_step(sine150[:400] / 32768 * m.STOCK_GAIN)
    for name, play, lw, xw, blocks in STRT0:
        table = m.loop_moving(
            sine150, [(0, lw, xw)] * blocks, m.rate_of(60), reverse=play == 1 << 8
        )
        top = m.max_step(table[1:])
        assert top <= 1.5 * steady150, (
            f"{name}: a step of {top} (steady state {steady150})"
        )
        print(f"{name}: max step {top:.5f}, steady state {steady150:.5f}")
        write(out / f"{name}.f32", table, check)

    # XFD 0 over the whole sample is SHOT's loop in both directions (the latched loop keeps the sample's last frame).
    for name, reverse in (("whole-fwd-hard", False), ("whole-rev-hard", True)):
        table = m.loop_moving(
            sine150, [(0, 127 << 8, 0)] * WHOLE_BLOCKS, m.rate_of(60), reverse=reverse
        )
        plain = (m.loop_rev if reverse else m.loop)(
            sine150, 0, len(sine150), m.rate_of(60), WHOLE_BLOCKS
        )
        assert np.array_equal(table, plain), f"{name}: not the plain loop"
        write(out / f"{name}.f32", table, check)

    # A stretch is continuous: its splices (raised-cosine crossfades of search-aligned grains) and its loop wraps step no more than the plain
    # sine does at the head's rate, within the same 1.5 times as the loops above; the end ramp of a one-shot only lowers the steps.
    long_sine = m.sine_plane(STRETCH_FRAMES, 160)
    if not check:
        (out / "sine4800-plane.i16").write_bytes(
            np.concatenate([long_sine, long_sine]).astype("<i2").tobytes()
        )
    for name, mode, note, speed, sw, lw, blocks in STRETCH:
        forward, loop = mode >= 2, mode in (1, 2)
        sign = 1 if forward else -1
        plane = long_sine
        lo, hi = m.frames_of(sw, STRETCH_FRAMES), m.frames_of(sw + lw, STRETCH_FRAMES)
        if mode == 3:
            first, lo = lo, 0  # FWD reads [0, END) from START
        else:
            first = None
        splices: list[int] = []
        table = m.stretch(
            plane,
            lo,
            hi,
            sign * m.rate_of(note),
            sign * m.speed_rate(speed),
            blocks,
            loop=loop,
            first=first,
            splices=splices,
        )
        rh = m.rate_of(note) / 65536
        base = m.max_step(plane[:400] / 32768 * m.STOCK_GAIN) * max(rh, 1)
        top = m.max_step(table[1:])
        print(
            f"{name}: {[s[1:] for s in splices]}, max step {top:.5f}, steady state {base:.5f}"
        )
        assert top <= 1.5 * base, f"{name}: a step of {top} (steady state {base})"
        write(out / f"{name}.f32", table, check)

    # Drums and a chord. The stretch keeps every hit of the break: none missed or played twice, each within 2 ms of its time and its
    # attack (the peak of its first 4 ms) within 1 dB of the sample's; a loop's wrap lands on the kick. The chord keeps its level (the
    # envelope's ripple within 0.5 dB of the sample's own) and its partials (the energy off them below -18 dB: no warble or buzz).
    planes = {"break": sm.break_plane(), "chord": sm.chord_plane()}
    if not check:
        for key, plane in planes.items():
            (out / f"{key}-plane.i16").write_bytes(
                np.concatenate([plane, plane]).astype("<i2").tobytes()
            )
    gain = float(m.STOCK_GAIN)
    for name, key, mode, speed, sw, lw, xw, blocks in PERCUSSIVE:
        plane = planes[key]
        frames = len(plane)
        forward, loop = mode >= 2, mode in (1, 2)
        sign = 1 if forward else -1
        lo, hi = m.frames_of(sw, frames), m.frames_of(sw + lw, frames)
        if mode == 3:
            first, lo = lo, 0
        else:
            first = None
        rg = m.speed_rate(speed)
        splices = []
        table = m.stretch(
            plane,
            lo,
            hi,
            sign * m.rate_of(60),
            sign * rg,
            blocks,
            loop=loop,
            first=first,
            xfd=xw,
            splices=splices,
        )
        kinds = [s[1] for s in splices]
        counts = ", ".join(
            f"{kinds.count(k)} {k}" for k in ("onset", "sync", "wrap", "ola")
        )
        if key == "chord":
            used = int(frames * 65536 / rg)
            ripple, own = sm.ripple_db(table[:used]), sm.ripple_db(plane / 32768)
            side = sm.sideband_db(table[:used], sm.CHORD_PARTIALS)
            print(
                f"{name}: {counts}; ripple {ripple:.2f} dB (the sample {own:.2f}), off the partials {side:.1f} dB"
            )
            assert ripple <= own + 0.5, f"{name}: the level ripples {ripple} dB"
            assert side <= -18, f"{name}: {side} dB off the partials"
        elif forward:
            n = len(table)
            expected = [
                (at, f)
                for p in range(4 if loop else 1)
                for f, _ in sm.BREAK_HITS
                if lo <= f < hi
                for at in [((f - (first or lo)) + p * (hi - lo)) * 65536 / rg]
                if at < n - 960
            ]
            missed, extra, late, attack = sm.hits(table, expected, plane, gain)
            print(
                f"{name}: {counts}; {len(expected)} hits, {missed} missed, {extra} extra, at most {late:.2f} ms off, attack {attack:+.2f} dB"
            )
            assert (missed, extra) == (0, 0), (
                f"{name}: {missed} missed, {extra} extra hits"
            )
            assert late <= 2 and attack >= -1, f"{name}: {late} ms, {attack} dB"
        else:
            print(f"{name}: {counts}")
        assert np.all(np.isfinite(table)) and np.max(np.abs(table)) < 1
        write(out / f"{name}.f32", table, check)

    planes["pluck"] = sm.pluck_plane()
    silent = np.zeros_like(planes["break"])
    if not check:
        (out / "pluck-plane.i16").write_bytes(
            np.concatenate([planes["pluck"]] * 2).astype("<i2").tobytes()
        )
        (out / "break-right-plane.i16").write_bytes(
            np.concatenate([silent, planes["break"]]).astype("<i2").tobytes()
        )
    for name, key, mode, speed, blocks in ONSETS:
        hard_right = key == "break-right"
        plane = planes["break" if hard_right else key]
        frames = len(plane)
        d = 1 if mode >= 2 else -1
        rg = m.speed_rate(speed)
        splices, trace = [], []
        args = dict(
            loop=False,
            first=0 if d > 0 else None,
            splices=splices,
            opts=dict(trace=trace),
        )
        if hard_right:
            left = m.stretch(
                silent, 0, frames, m.rate_of(60), rg, blocks, plane_r=plane
            )
            assert not np.any(left), f"{name}: the silent left plane sounds"
            write(out / f"{name}-l.f32", left, check)
            table = m.stretch(
                silent,
                0,
                frames,
                m.rate_of(60),
                rg,
                blocks,
                plane_r=plane,
                right=True,
                **args,
            )
        else:
            table = m.stretch(
                plane, 0, frames, d * m.rate_of(60), d * rg, blocks, **args
            )
        found = sorted(s[2] for s in splices if s[1] in ("onset", "slow"))
        if name == "break-quarter":
            # at a quarter of the speed the head waits in each tail: every hit still plays once (the model's cursors), within 2 ms
            # by the onsets of the sound, and no search splices the head onto itself
            pos = sm.sounding(trace)
            for f, _ in sm.BREAK_HITS[1:]:
                assert len(sm.played(pos, f)) == 1, (
                    f"{name}: the hit at {f} plays {len(sm.played(pos, f))} times"
                )
            assert not [
                s for s in splices if s[1] == "ola" and abs(s[2] - s[3]) <= 1
            ], f"{name}: a splice of the head onto itself"
            expected = [(f * 65536 / rg, f) for f, _ in sm.BREAK_HITS]
            missed, _, late, attack = sm.hits(table, expected, plane, gain)
            print(
                f"{name}: onsets at {found}; {len(expected)} hits once, {missed} missed, attack {attack:+.2f} dB"
            )
            assert missed == 0 and attack >= -1, f"{name}: {missed} missed, {attack} dB"
        elif d > 0 and key != "pluck":
            n = len(table)
            expected = [
                (f * 65536 / rg, f)
                for f, _ in sm.BREAK_HITS
                if f * 65536 / rg < n - 960
            ]
            missed, extra, late, attack = sm.hits(table, expected, plane, gain)
            print(
                f"{name}: onsets at {found}; {len(expected)} hits, {missed} missed, {extra} extra, at most {late:.2f} ms off, attack {attack:+.2f} dB"
            )
            assert (missed, extra) == (0, 0), (
                f"{name}: {missed} missed, {extra} extra hits"
            )
            assert late <= 2 and attack >= -1, f"{name}: {late} ms, {attack} dB"
        else:
            pos = sm.sounding(trace)
            first = 0 if d > 0 else frames - 1
            hits = [
                f
                for f in (
                    sm.PLUCK_NOTES if key == "pluck" else [f for f, _ in sm.BREAK_HITS]
                )
                if f
            ]
            late = []
            near = 64 if key == "pluck" else 8  # a soft start is placed to a hop
            for f in hits:
                assert any(abs(q - f) <= 128 for q in found), (
                    f"{name}: no onset at {f} ({found})"
                )
                at = sm.played(pos, f, d, near, near + 88)
                assert len(at) == 1, f"{name}: the hit at {f} plays {len(at)} times"
                due = abs(first - (f + near)) * 65536 / rg
                late.append(abs(at[0] - due) / 48)
            assert all(any(abs(q - f) <= 128 for f in [0, *hits]) for q in found), (
                f"{name}: an onset at no hit ({found})"
            )
            print(
                f"{name}: onsets at {found}; {len(hits)} hits once, at most {max(late):.2f} ms off"
            )
            assert max(late) <= 2, f"{name}: {max(late)} ms"
        assert np.all(np.isfinite(table)) and np.max(np.abs(table)) < 1
        write(out / (f"{name}-r.f32" if hard_right else f"{name}.f32"), table, check)

    # The onset map.
    planes["pairs"] = sm.pairs_plane()
    if not check:
        (out / "pairs-plane.i16").write_bytes(
            np.concatenate([planes["pairs"]] * 2).astype("<i2").tobytes()
        )
    for name, key, mode, speeds, sw, lw, xw, mo in MAPPED:
        plane = planes[key]
        frames = len(plane)
        forward, loop = mode >= 2, mode in (1, 2)
        d = 1 if forward else -1
        lo, hi = m.frames_of(sw, frames), m.frames_of(sw + lw, frames)
        first, lo = (lo, 0) if mode == 3 else (None, lo)
        heap = map_words(plane, mo.get("cap", 256))
        if not check:
            (out / f"{name}.u32").write_bytes(np.asarray(heap, "<u4").tobytes())
        rates = [d * m.speed_rate(u) for u, n in speeds for _ in range(n)]
        splices, trace = [], []
        table = m.stretch(
            plane,
            lo,
            hi,
            d * m.rate_of(mo.get("note", 60)),
            rates,
            len(rates),
            loop=loop,
            first=first,
            xfd=xw,
            splices=splices,
            opts=dict(
                trace=trace,
                map=[w & 0x0FFFFFFF for w in heap[2:]],
                covered=heap[0],
                map_from=mo.get("map_from", 0),
            ),
        )
        kinds = [s[1] for s in splices]
        counts = ", ".join(f"{kinds.count(k)} {k}" for k in sorted(set(kinds)))
        if (
            not loop and "cap" not in mo and "note" not in mo
        ):  # (past the list the detector does what it does with a flam)
            pos = sm.sounding(trace)
            hits = [
                f
                for f in (
                    [h[0] for h in sm.PAIRS_HITS]
                    if key == "pairs"
                    else sm.PLUCK_NOTES
                    if key == "pluck"
                    else [h[0] for h in sm.BREAK_HITS]
                )
                if f
            ]
            near = 64 if key == "pluck" else 8
            start = (first or 0) if d > 0 else hi - 1
            rg = abs(rates[0])
            late = []
            for f in hits:
                at = sm.played(pos, f, d, near, near + 88)
                assert len(at) == 1, f"{name}: the hit at {f} plays {len(at)} times"
                late.append(abs(at[0] - abs(start - (f + near)) * 65536 / rg) / 48)
            print(
                f"{name}: {counts}; {len(hits)} hits once, at most {max(late):.2f} ms off"
            )
            assert max(late) <= 2, f"{name}: {max(late)} ms"
        else:
            print(f"{name}: {counts}")
        if key == "pairs" and "cap" not in mo and "map_from" not in mo:
            assert "park" in kinds and "unpark" in kinds, f"{name}: no wait"
        if "cap" in mo:
            assert "live" in kinds, f"{name}: the detector did not take over"
        assert np.all(np.isfinite(table)) and np.max(np.abs(table)) < 1
        write(out / f"{name}.f32", table, check)

    # SPEED turned at a loop's wrap: every pass of the loop starts with one splice to the kick (the model's splice log), and the hits
    # before the turn and after it play (the wrap count is the kicks).
    plane = planes["break"]
    lo, hi = m.frames_of(8192, len(plane)), m.frames_of(8192 + 19456, len(plane))
    for name, xw, u0, n0, u1, n1, wraps, snaps in SPEED_TURNS:
        splices = []
        rates = [m.speed_rate(u0)] * n0 + [m.speed_rate(u1)] * n1
        table = m.stretch(
            plane,
            lo,
            hi,
            m.rate_of(60),
            rates,
            len(rates),
            loop=True,
            xfd=xw,
            splices=splices,
        )
        found = [s for s in splices if s[1] == "wrap"]
        slowed = [s for s in splices if s[1] == "snap"]
        print(
            f"{name}: wraps at {[s[0] for s in found]}, the grid's own at {[s[0] for s in slowed]}"
        )
        assert len(found) == wraps and len(slowed) == snaps, (
            f"{name}: {len(found)} wrap splices, {len(slowed)} grid wraps"
        )
        assert np.all(np.isfinite(table)) and np.max(np.abs(table)) < 1
        write(out / f"{name}.f32", table, check)
