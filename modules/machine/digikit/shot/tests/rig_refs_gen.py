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

from tools.devtools.rig_refs import write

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


def slug(device: str) -> str:
    return device_label(device).replace(" ", "-")


def device_label(device: str) -> str:
    """How a case and its tables name a device: by what its adapter renders, not by its id."""
    return "left and right" if device in PAIRED else "left only"


def generate(check: bool) -> None:
    """The tables and the toml of the shot machine: the model's output (`shot_model.model`) for the scenarios of the retired Python test, with the rig's own
    cursor rate where the test took the model's rate from the rig. Run it again only to compare (--check); the toml is then edited by hand."""
    mod = HERE
    sys.path.insert(0, str(mod))
    import shot_model as t  # type: ignore[import-not-found]

    out = mod / "rig"
    cases: list[str] = []
    n = t.FRAMES
    pcm12 = np.concatenate([t.LEFT, t.RIGHT]).astype("<i2")
    (out / "ref").mkdir(parents=True, exist_ok=True)
    if not check:
        (out / "ref/pcm-1-2.i16").write_bytes(pcm12.tobytes())
        (out / "ref/pcm-3-4.i16").write_bytes(
            np.concatenate([t.pcm(3), t.pcm(4)]).astype("<i2").tobytes()
        )
        plane = t.sine_plane(1600, 160)
        (out / "ref/sine-plane.i16").write_bytes(
            np.concatenate([plane, plane]).astype("<i2").tobytes()
        )

    def params_text(d: dict) -> str:
        return "{ " + ", ".join(f"{k} = {v}" for k, v in d.items()) + " }"

    def pool_text(
        index=0,
        frames=n,
        rate=t.RATE_HZ,
        channels=2,
        token=t.TOKEN,
        planes="ref/pcm-1-2.i16",
        extra="",
    ) -> str:
        return (
            f"[[case.pool]]\nindex = {index}\nframes = {frames}\nrate = {rate}\nchannels = {channels}\ntoken = {token}\n"
            f'planes = "{planes}"\n{extra}\n'
        )

    def case(name, devices, pools, steps, checks, right=False) -> None:
        text = f'[[case]]\nname = "{name}"\ndevices = {devices!r}\ncontext = "friendly"\n'.replace(
            "'", '"'
        )
        text += (
            f'pool_ctl = "_shot_sample_ctl"\nright = {"true" if right else "false"}\n\n'
            + "\n".join(pools)
            + "\n"
        )
        for st in steps:
            text += "[[case.step]]\n"
            for key in ("note", "vel", "params", "blocks", "trigger", "pokes"):
                if key in st:
                    v = st[key]
                    text += f"{key} = {params_text(v) if key == 'params' else str(v).lower() if isinstance(v, bool) else v}\n"
            text += "\n"
        for c in checks:
            text += "[[case.check]]\n" + c + "\n\n"
        cases.append(text)

    def table(fname: str, arr) -> str:
        write(out / f"ref/{fname}.f32", arr, check)
        return fname

    def eq(fname: str, blocks=None, channel=None) -> str:
        r = f"blocks = [{blocks[0]}, {blocks[1]}]\n" if blocks else ""
        ch = f'channel = "{channel}"\n' if channel else ""
        return f'kind = "matches-table"\nfile = "ref/{fname}.f32"\n{r}{ch}atol = 0'

    DEF = {"smp": 0, "start": 0, "end": 0x7F00, "play": t.FWD, "pitch": 0x4000}

    def playback(
        name, devices, note=60, blocks=8, shot_kw=None, pool_kw=None, **params
    ) -> None:
        kw = shot_kw or {}
        s = t.Shot(PAIRED[0], **kw)
        gl, gr, wl, wr, (start, end, rate) = t.check(
            s, note=note, blocks=blocks, **params
        )
        assert np.array_equal(gl, wl) and np.array_equal(gr, wr)
        p = {**DEF, "smp": kw.get("index", 0) << 8, **params}
        want = t.expected_rate(
            note, p["pitch"], kw.get("rate", t.RATE_HZ), p["play"] >> 8 <= 1
        )
        tag = re.sub(r"[^a-z0-9]+", "-", name.lower().replace("+", "p")).strip("-")
        checks = [
            eq(table(f"{tag}-l", wl)),
            eq(table(f"{tag}-r", wr), channel="right"),
            f'kind = "cursor"\nblock = {blocks - 1}\nindex = 4\nequals = {want}\ntol = {max(2, abs(want) >> 17)}\nsigned = true',
        ]
        case(
            name,
            PAIRED,
            [
                pool_text(
                    index=kw.get("index", 0),
                    channels=kw.get("channels", 2),
                    rate=kw.get("rate", t.RATE_HZ),
                )
            ],
            [{"note": note, "vel": 100, "params": p, "blocks": blocks}],
            checks,
            right=True,
        )

    # default parameters play the whole sample with distinct channels (every rig device; one without a pair renders the left channel only, after the silent trig edge block)
    for device in ALL:
        s = t.Shot(device)
        gl, gr, wl, wr, _ = t.check(s)
        assert np.array_equal(gl, wl)
        first = 0 if device in PAIRED else 1
        checks = [
            eq(table(f"default-{slug(device)}-l", wl), blocks=(first, first + 8)),
            'kind = "peak"\nmin = 0.04',
            f'kind = "cursor"\nblock = {first + 7}\nindex = 4\nequals = 65536\ntol = 2\nsigned = true',
        ]
        if device in PAIRED:
            checks.append(eq(table(f"default-{slug(device)}-r", wr), channel="right"))
        case(
            f"default parameters play the whole sample ({device_label(device)})",
            [device],
            [pool_text()],
            [{"note": 60, "vel": 100, "params": DEF, "blocks": 8 + first}],
            checks,
            right=device in PAIRED,
        )
    for tag, params in {
        "window": {"start": 40 * 256, "end": 100 * 256},
        "end-only": {"start": 0, "end": 50 * 256},
        "reverse": {"start": 0, "end": 90 * 256, "play": t.REV},
        "reverse-start": {"start": 20 * 256, "end": 127 * 256, "play": t.REV},
    }.items():
        playback(f"start end and play select the frames: {tag}", PAIRED, **params)
    for tag, (note, pitch) in {
        "note+12": (72, 0x4000),
        "note-12": (48, 0x4000),
        "pitch+12": (60, 96 * 256),
        "pitch-12": (60, 32 * 256),
        "note+7,pitch+2.25": (67, 70 * 256),
    }.items():
        playback(
            f"pitch is the note plus the pitch parameter: {tag}",
            PAIRED,
            note=note,
            pitch=pitch,
        )
    playback(
        "a source rate of 24 kHz scales the cursor",
        PAIRED,
        blocks=12,
        shot_kw={"rate": 24000},
    )
    playback("a mono sample plays centred", PAIRED, shot_kw={"channels": 1})
    playback("another pool entry reads its own record", PAIRED, shot_kw={"index": 3})

    # two SMP values pick two records
    third = t.pcm(3)
    for device in ALL:
        s = t.Shot(device, index=2)
        first_w = t.model(s.left, 0, n, 65536, False, 8)
        second_w = t.model(third, 0, n, 65536, False, 8)
        e = 0 if device in PAIRED else 1
        pools = [
            pool_text(index=2),
            pool_text(
                index=5,
                token=t.TOKEN + 1,
                planes="ref/pcm-3-4.i16",
                extra="plane_l = 0x200F4000\nplane_r = 0x200FC000\n",
            ),
        ]
        a, b = (0, 8 + e), (8 + e, 16 + 2 * e)
        checks = [
            eq(
                table(f"two-records-{slug(device)}-first", first_w),
                blocks=(a[0] + e, a[1]),
            ),
            eq(
                table(f"two-records-{slug(device)}-second", second_w),
                blocks=(b[0] + e, b[1]),
            ),
        ]
        case(
            f"two SMP values pick two records ({device_label(device)})",
            [device],
            pools,
            [
                {
                    "note": 60,
                    "vel": 100,
                    "params": {**DEF, "smp": 2 << 8},
                    "blocks": 8 + e,
                },
                {
                    "note": 60,
                    "vel": 100,
                    "params": {**DEF, "smp": 5 << 8},
                    "blocks": 8 + e,
                },
            ],
            checks,
        )

    # an unpublished SMP plays the nearest published entry below it, else above (entries 2 and 5 are published)
    for device in ALL:
        e = 0 if device in PAIRED else 1
        pools = [
            pool_text(index=2),
            pool_text(
                index=5,
                token=t.TOKEN + 1,
                planes="ref/pcm-3-4.i16",
                extra="plane_l = 0x200F4000\nplane_r = 0x200FC000\n",
            ),
        ]
        picks = [
            (4 << 8, "first"),
            (6 << 8, "second"),
            (1 << 8, "first"),
            (0x7F00, "second"),
            (0x13C9, "second"),
        ]
        case(
            f"an unpublished SMP plays the nearest published entry below it, else above ({device_label(device)})",
            [device],
            pools,
            [
                {
                    "note": 60,
                    "vel": 100,
                    "params": {**DEF, "smp": w},
                    "blocks": 8 + e,
                }
                for w, _ in picks
            ],
            [
                f'kind = "matches-table"\nfile = "ref/two-records-{slug(device)}-{which}.f32"\nblocks = [{(8 + e) * k + e}, {(8 + e) * k + e + 8}]\natol = 0'
                for k, (_, which) in enumerate(picks)
            ],
        )

    # an unpublished or out-of-range SMP (also a modulated word) plays the nearest published entry: entry 0 here, the same output as the default case
    for smp, label in (
        (7 << 8, "SMP 7"),
        (15 << 8, "SMP 15"),
        (16 << 8, "SMP 16"),
        (0x13C9, "modulated 0x13c9"),
        (0x7F00, "modulated 0x7f00"),
    ):
        case(
            f"an unpublished or out-of-range SMP plays the nearest published entry: {label}",
            PAIRED,
            [pool_text()],
            [{"note": 60, "vel": 100, "params": {**DEF, "smp": smp}, "blocks": 8}],
            [
                f'kind = "matches-table"\nfile = "ref/default-{slug(PAIRED[0])}-l.f32"\natol = 0',
                f'kind = "matches-table"\nfile = "ref/default-{slug(PAIRED[0])}-r.f32"\nchannel = "right"\natol = 0',
            ],
            right=True,
        )
    case(
        "the voice ends after the sample",
        PAIRED,
        [pool_text()],
        [{"note": 60, "vel": 100, "params": DEF, "blocks": 12}],
        [
            '# 200 frames are 7 blocks: DK_DONE ends the voice\nkind = "voice-ends"\nafter = 0\nwithin = 10',
            'kind = "peak"\nblocks = [11, 12]\nmax = 0',
        ],
    )
    for device in ALL:
        e = 0 if device in PAIRED else 1
        checks = [
            'kind = "peak"\nblocks = [%d, %d]\nmin = 0.0001' % (e, 2 + e),
            'kind = "peak"\nblocks = [%d, %d]\nmax = 0' % (2 + e, 3 + e),
        ]
        if device in PAIRED:
            checks += [
                'kind = "voice-ends"\nafter = 1\nwithin = 2',
                'kind = "peak"\nchannel = "right"\nblocks = [2, 3]\nmax = 0',
            ]
        case(
            f"a stale token is silent and ends the voice ({device_label(device)})",
            [device],
            [pool_text()],
            [
                {"note": 60, "vel": 100, "params": DEF, "blocks": 2 + e},
                {"trigger": False, "blocks": 1, "pokes": [["rec", 1, t.TOKEN + 1]]},
            ],
            checks,
            right=device in PAIRED,
        )
    for tag, pokes in {
        "not-ready": [["rec", 0, 0]],
        "closed": [["ctl", 0, 1]],
        "bad-fmt": [["rec", 5, 2]],
        "empty": [["rec", 2, 0]],
    }.items():
        pokes = [
            *pokes,
            ["rec", 6, 0xFFFFFFF0],
            ["rec", 7, 0xFFFFFFF0],
        ]  # a bad plane address: reading it would fault
        case(
            f"an entry that is not playable is silent with no PCM read: {tag}",
            PAIRED,
            [pool_text()],
            [{"note": 60, "vel": 100, "params": DEF, "blocks": 2, "pokes": pokes}],
            ['kind = "peak"\nmax = 0', 'kind = "peak"\nchannel = "right"\nmax = 0'],
            right=True,
        )
    # a dear block of the reader: a loop of 30 frames that most reads cross, four octaves up. The steady ceiling is the voice cost
    # that module.toml claims for the device (`machines.voice_cost`); the first block is the note-on block.
    dear = {
        "smp": 0,
        "start": t.word_of(170),
        "end": 0x7F00,
        "play": t.FWD_L,
        "pitch": 0x4000,
    }
    for device in ALL:
        limits = (
            # the first block is the note-on block
            [("first", 6712), ("steady", '"claim"')]
            if device in PAIRED
            # the first block is the silent trig block, the note-on runs in the second; "idle" is the last block
            else [("steady", 7341), ("idle", '"claim"')]
        )
        case(
            f"instruction count is inside the ceiling ({device_label(device)})",
            [device],
            [pool_text()],
            [{"note": 108, "vel": 100, "params": dear, "blocks": 4}],
            [
                f'kind = "instructions"\nof = "{of}"\nmax = {limit}'
                for of, limit in limits
            ],
        )

    # live parameter changes: the model's schedule, the reader's cursor and the voice's end
    def live(
        name, first, first_blocks, later, later_blocks, expect, extra_checks=()
    ) -> None:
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
        tag = re.sub(r"[^a-z0-9]+", "-", name.lower().replace("+", "p")).strip("-")
        case(
            name,
            PAIRED,
            [pool_text()],
            [
                {
                    "note": 60,
                    "vel": 100,
                    "params": {**DEF, **first},
                    "blocks": first_blocks,
                },
                {"trigger": False, "params": later, "blocks": later_blocks},
            ],
            [
                eq(table(f"{tag}-l", wl)),
                eq(table(f"{tag}-r", wr), channel="right"),
                *extra_checks,
            ],
            right=True,
        )

    live(
        "a live play flip to reverse turns at the current cursor",
        {},
        3,
        {"play": t.REV},
        8,
        {0: (False, 0, n), 3: (True, 0, n)},
        ['kind = "cursor"\nblock = 2\nindex = 2\nequals = 96'],
    )
    case(
        "a live play flip to reverse goes back from the cursor without a reset",
        PAIRED,
        [pool_text()],
        [
            {"note": 60, "vel": 100, "params": DEF, "blocks": 3},
            {"trigger": False, "params": {"play": t.REV}, "blocks": 1},
        ],
        [
            'kind = "cursor"\nblock = 3\nindex = 2\nequals = 64',
            'kind = "cursor"\nblock = 3\nindex = 3\nequals = 0',
        ],
        right=True,
    )
    for mode, tag in ((t.FWD_L, "fwd-loop"), (t.REV_L, "rev-loop")):
        reverse = mode == t.REV_L
        s = t.Shot(PAIRED[0])
        params = {"start": t.word_of(40), "end": t.word_of(100), "play": mode}
        s.start(params=params)
        left, right = s.step(6)
        step = -65536 if reverse else 65536
        wl, wr = (
            t.model(p, 40, 100, step, reverse, 6, loop=True) for p in (s.left, s.right)
        )
        assert np.array_equal(left, wl) and np.array_equal(right, wr)
        case(
            f"a loop mode repeats the region seamlessly: {tag}",
            PAIRED,
            [pool_text()],
            [{"note": 60, "vel": 100, "params": {**DEF, **params}, "blocks": 6}],
            [
                eq(table(f"loop-{tag}-l", wl)),
                eq(table(f"loop-{tag}-r", wr), channel="right"),
                'kind = "cursor"\nblock = 5\nindex = 5\nequals = 0',
                'kind = "voice-active"\nblock = 5',
            ],
            right=True,
        )
    # a live switch from a loop to fwd ends at the end with the ramp
    s = t.Shot(PAIRED[0])
    params = {"start": t.word_of(40), "end": t.word_of(100), "play": t.FWD_L}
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
    case(
        "a live switch from a loop to fwd ends at end with the ramp",
        PAIRED,
        [pool_text()],
        [
            {"note": 60, "vel": 100, "params": {**DEF, **params}, "blocks": 3},
            {"trigger": False, "params": {"play": t.FWD}, "blocks": 3},
        ],
        [
            eq(table("loop-to-fwd-l", wl)),
            eq(table("loop-to-fwd-r", wr), channel="right"),
            'kind = "voice-ends"\nafter = 0\nwithin = 5',
        ],
        right=True,
    )
    live(
        "a live end moved behind the cursor fades the block and ends the voice",
        {},
        3,
        {"end": t.word_of(50)},
        4,
        {0: (False, 0, n), 3: (False, 0, 50)},
        ['kind = "voice-ends"\nafter = 0\nwithin = 6'],
    )
    live(
        "a live end moved above the cursor continues to the new end",
        {"end": t.word_of(100)},
        2,
        {"end": 0x7F00},
        6,
        {0: (False, 0, 100), 2: (False, 0, n)},
    )
    live(
        "a live start above the cursor does not change forward play",
        {},
        3,
        {"start": t.word_of(150)},
        5,
        {0: (False, 0, n), 3: (False, t.word_of(150), n)},
    )
    live(
        "a live start above the cursor ends reverse play with the ramp",
        {"play": t.REV},
        2,
        {"start": t.word_of(150)},
        3,
        {0: (True, 0, n), 2: (True, t.word_of(150), n)},
        [
            'kind = "cursor"\nblock = 1\nindex = 2\nequals = 135',
            'kind = "voice-ends"\nafter = 0\nwithin = 4',
        ],
    )
    live(
        "a live end at or below start in reverse ends the voice with the ramp",
        {"play": t.REV, "start": t.word_of(20)},
        2,
        {"start": t.word_of(120), "end": t.word_of(100)},
        3,
        {0: (True, 20, n), 2: (True, 120, 100)},
        ['kind = "voice-ends"\nafter = 0\nwithin = 4'],
    )
    # an END at or before START plays the piece between them (src/shot_piece.h), at least the closest knobs' (2 frames of the 200)
    w = t.word_of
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
        p = {**DEF, **params}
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
            e = 0 if device in PAIRED else 1
            checks = [eq(table(f"{slug_tag}-l", wl), blocks=(e, 8 + e))]
            if device in PAIRED:
                assert np.array_equal(right, wr), (tag, device)
                checks.append(eq(table(f"{slug_tag}-r", wr), channel="right"))
            checks.append('kind = "peak"\nmin = 0.001')
            if loop and device in PAIRED:  # DN2's rig has no active word
                checks.append(f'kind = "voice-active"\nblock = {7 + e}')
            case(
                f"an end at or before start plays the piece between: {tag} ({device_label(device)})",
                [device],
                [pool_text()],
                [{"note": 60, "vel": 100, "params": p, "blocks": 8 + e}],
                checks,
                right=device in PAIRED,
            )
    # the shortest is the knobs' closest gap (16 words): 3 frames of 6400, the same output as END turned as close to START as it goes
    tone = t.sine_plane(6400, 64)
    first = int(np.ceil(3216 * 32512 / 6400))
    assert t.region(first, first + 16, 6400) == (3216, 3219)
    want = table("crossed-length-6400", t.model(tone, 3216, 3219, 65536, False, 2))
    for tag, (start, end) in (
        ("at the closest knob positions", (first, first + 16)),
        ("equal", (first, first)),
        ("crossed by less", (first + 8, first)),
    ):
        assert t.region(start, end, 6400) == (3216, 3219), tag
        case(
            f"the shortest piece of a longer sample: {tag}",
            PAIRED,
            [pool_text(frames=6400, planes="ref/gen-tone-6400.i16")],
            [
                {
                    "note": 60,
                    "vel": 100,
                    "params": {**DEF, "start": start, "end": end},
                    "blocks": 2,
                }
            ],
            [eq(want), eq(want, channel="right")],
            right=True,
        )
    # 5080 frames are 2.5 frames of the closest gap: a tie, which the SHARC's FIX rounds to even (2), and the C must too
    first = int(np.ceil(2576 * 32512 / 5080))
    assert t.region(first, first, 5080) == (2576, 2578)
    want = table("crossed-tie-5080", t.model(tone[:5080], 2576, 2578, 65536, False, 2))
    case(
        "the shortest piece at a rounding tie is even",
        PAIRED,
        [pool_text(frames=5080, planes="ref/gen-tone-6400.i16")],
        [
            {
                "note": 60,
                "vel": 100,
                "params": {**DEF, "start": first, "end": first},
                "blocks": 2,
            }
        ],
        [eq(want)],
    )
    live(
        "a live crossing behind the cursor ends the voice with the ramp",
        {},
        3,
        {"start": w(60), "end": w(20)},
        3,
        {0: (False, 0, n), 3: (False, 20, 60)},
        ['kind = "voice-ends"\nafter = 0\nwithin = 5'],
    )
    live(
        "a live crossing ahead of the cursor plays on to the later marker",
        {},
        1,
        {"start": w(150), "end": w(100)},
        6,
        {0: (False, 0, n), 1: (False, 100, 150)},
        ['kind = "voice-ends"\nafter = 0\nwithin = 6'],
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
    case(
        "a live end swept past start and back in a loop keeps looping",
        PAIRED,
        [pool_text()],
        [{"note": 60, "vel": 100, "params": {**DEF, **params}, "blocks": 3}]
        + [
            {"trigger": False, "params": {"end": w(end)}, "blocks": 2}
            for end, _ in sweep
        ],
        [
            eq(table("crossed-live-sweep-l", wl)),
            eq(table("crossed-live-sweep-r", wr), channel="right"),
            f'kind = "voice-active"\nblock = {blocks - 1}',
        ],
        right=True,
    )
    # an LFO on one edge of a loop, a block at a time: the cursor may move only when it wraps, never in every block (a ramp sample shows each move as
    # a jump). Two octaves down, so that the edge moves much faster than the sound
    frames = 1600
    ramp = np.rint(np.linspace(-16000, 16000, frames)).astype(np.int16)
    ramp_file = out / "ref/gen-ramp-1600.i16"
    ramp_bytes = np.concatenate([ramp, ramp]).astype("<i2").tobytes()
    if check:
        assert ramp_file.read_bytes() == ramp_bytes
    else:
        ramp_file.write_bytes(ramp_bytes)
    # (name, PLAY, the edge the LFO moves, its range, the other edge, the blocks of a cycle)
    for tag, mode, edge, lo, hi, other, periods in (
        ("forward loop, END across START", t.FWD_L, "end", 8, 120, 64, (75, 24, 8)),
        (
            "forward loop, START rising and falling",
            t.FWD_L,
            "start",
            8,
            100,
            127,
            (75, 24),
        ),
        ("reverse loop, END rising and falling", t.REV_L, "end", 16, 120, 8, (75, 24)),
        ("reverse loop, END across START", t.REV_L, "end", 8, 120, 64, (75, 24, 8)),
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
            wraps: list[int] = []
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
                moved=wraps,
            )
            name = f"lfo-{'rev' if reverse else 'fwd'}-{edge}-{lo}-{hi}-{period}"
            steps = [
                f"{{ note = 36, vel = 100, params = {params_text({**DEF, edge: words[0], fixed: other * 256, 'play': mode})} }}"
            ] + [
                f"{{ trigger = false, params = {{ {edge} = {word} }} }}"
                for word in words[1:]
            ]
            pool = pool_text(frames=frames, planes="ref/gen-ramp-1600.i16")
            cases.append(
                f'[[case]]\nname = "an LFO, {tag}: {period} blocks a cycle"\ndevices = ["{PAIRED[0]}"]\ncontext = "friendly"\n'
                f'pool_ctl = "_shot_sample_ctl"\nstep = [\n  '
                + ",\n  ".join(steps)
                + f",\n]\n\n{pool}\n"
                f"[[case.check]]\n{eq(table(name, y))}\n\n"
                f'[[case.check]]\nkind = "jumps"\nabove = 0.001\nmax = {len(wraps)}\nper_second = 750\n'
            )
    # a moving edge at a pitch between frames: every sample as the model with exact neighbours. The difference stays far below the linear
    # interpolation's own error on this tone (about -74 dB), also at each place in a block
    tone = t.sine_plane(1600, 160)
    # pitches where both voices round the rate the same way. On DT2 the fine pitch is the stock tune word (256 for a semitone): `tune`
    for pitch_tag, note, pitch, tune in (
        ("7 semitones up", 67, 0x4000, None),
        ("7 semitones down", 53, 0x4000, None),
        ("three quarters of a semitone up", 60, 0x4000 + 512, 0x4000 + 192),
    ):
        for tag, mode, edge, lo, hi, other in (
            ("forward loop, START moving", t.FWD_L, "start", 8, 100, 127),
            ("reverse loop, END moving", t.REV_L, "end", 16, 120, 8),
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
                tone,
                a,
                b,
                t.expected_rate(note, pitch, reverse=reverse),
                reverse,
                blocks,
                expect,
                loop=True,
            )
            name = f"pitched-{edge}-{note}-{pitch}"
            steps = [
                f"{{ note = {note}, vel = 100, params = {params_text({**DEF, edge: words[0], fixed: other * 256, 'play': mode, 'pitch': tune or pitch})} }}"
            ]
            steps += [
                f"{{ trigger = false, params = {{ {edge} = {word} }} }}"
                for word in words[1:]
            ]
            pool = pool_text(frames=1600, planes="ref/sine-plane.i16")
            ref = table(name, y)
            on_tune = "pitch_on_tune = true\n" if tune else ""
            cases.append(
                f'[[case]]\nname = "exact neighbours with a moving edge: {tag}, {pitch_tag}"\ndevices = ["{PAIRED[0]}"]\ncontext = "friendly"\n{on_tune}'
                f'pool_ctl = "_shot_sample_ctl"\nstep = [\n  '
                + ",\n  ".join(steps)
                + f",\n]\n\n{pool}\n"
                f"[[case.check]]\n{eq(ref)}\n\n"
                f'[[case.check]]\nkind = "residual"\nfile = "ref/{ref}.f32"\nmax_db = -90\nblock_db = -90\n'
            )
    # a pure tone keeps its level at any pitch (the fit of test_a_pure_tone_keeps_its_level_at_any_pitch)
    amp = 16000 / 32768 * float(t.STOCK_GAIN)
    for tag, note in (("unison", 60), ("octave-up", 72), ("octave-down", 48)):
        case(
            f"a pure tone keeps its level at any pitch: {tag}",
            PAIRED,
            [pool_text(frames=1600, planes="ref/sine-plane.i16")],
            [{"note": note, "vel": 100, "params": DEF, "blocks": 20}],
            [
                f'# 300 Hz at 48 kHz scaled by the speed; the amplitude 16000 / 32768 * 0.4045 within 2 %\nkind = "tone-fit"\nfreq = {300 * 2 ** ((note - 60) / 12)!r}\n'
                f"amp = {amp!r}\ntol = {amp * 0.02!r}\nblocks = [2, 18]"
            ],
        )
    header = (
        "# the shot machine on the SHARC-only rig (replaces the retired Python test).\n"
        "# The tables ref/*.f32 are pins: a guard against an accidental change of the numbers, not proof that they are right. A Python model that follows the\n"
        "# reader's own steps writes them (tools/devtools/rig_refs.py shot); the PCM of the pool entries is ref/pcm-*.i16 (the numpy generator's int16 words).\n"
        "# The count word of the pool's control set is checked after every block.\n\n"
    )
    if not check:
        (out / "shot.toml").write_text(header + "\n".join(cases))
        print(f"{out / 'shot.toml'}: {len(cases)} cases")
    from rig_refs_playback import generate_playback  # type: ignore[import-not-found]

    generate_playback(out, t, check)
