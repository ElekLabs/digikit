"""Fixtures and case table of the sample playback checks of the shot machine: `tests/rig/shot-playback.toml`, the planes `ref/gen-*.i16` and the tables `ref/pair-*.f32`.

Called by `generate` of rig_refs_gen.py (run it through tools/devtools/rig_refs.py). Everything here is a generated signal (a pure tone, a constant, a
ramp of marker values, noise of the shared seeds), never a real sample. Four groups, each for both rig devices (DT2 renders a left and a right channel,
DN2 the left channel after a silent trig edge block):

  pitch   a pure tone played at a note and a fine tune: the output frequency is the tone's times 2^((note - 60 + (PITCH - neutral) * 3 / 2048) / 12)
  end     the sample is followed in memory by a marker; at a raised pitch the cursor and the interpolation must never read it
  level   a constant and a tone at velocity 127 come out as the file amplitude times the stock gain; mono is centred; the channels keep their balance
  pair    a second note on a voice that played another sample (mono or stereo, mid-note or after the end) starts at frame 0 on both channels
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

from tools.devtools.rig_refs import write

TONE_FRAMES = 6400
TONE_PERIOD = 64  # 750 Hz at 48 kHz
TONE_AMP = 16000
TONE_HZ = 48000 / TONE_PERIOD
MARKER = 30000
END_FRAMES = 200
END_DC = 8192
GAIN = float(np.uint32(0x3ECF1AA0).view(np.float32))  # DK_SAMPLE_STOCK_GAIN
PITCH_UNIT = (
    3 / 2048
)  # semitones per PITCH word (DN2); on DT2 the word is the stock tune: TUNE_UNIT = 1/256 semitone
TUNE_UNIT = 1 / 256
NEUTRAL = 0x4000
PLANE_L, PLANE_R = 0x200F0000, 0x200F8000  # the default planes of the kit


def tone(frames: int = TONE_FRAMES) -> np.ndarray:
    return np.rint(
        TONE_AMP * np.sin(2 * np.pi * np.arange(frames) / TONE_PERIOD)
    ).astype(np.int16)


def stereo(left: np.ndarray, right: np.ndarray) -> bytes:
    return np.concatenate([left, right]).astype("<i2").tobytes()


def semitones(note: int, pitch: int) -> float:
    return note - 60 + (pitch - NEUTRAL) * PITCH_UNIT


def rate(note: int, pitch: int, unit: float = PITCH_UNIT) -> float:
    return 2 ** ((note - 60 + (pitch - NEUTRAL) * unit) / 12)


def params(sample: int = 0, pitch: int = NEUTRAL) -> str:
    return (
        f"{{ sample = {sample}, start = 0, end = 32512, play = 768, pitch = {pitch} }}"
    )


class Emitter:
    """Writes the cases of one file. A case is given in voice blocks; for DN2 the emitter adds the silent trig edge block of each trigger."""

    def __init__(self) -> None:
        self.text: list[str] = []

    def pool(
        self,
        index: int,
        frames: int,
        planes: str,
        token: int = 7,
        channels: int = 2,
        plane_l: int | None = None,
        plane_r: int | None = None,
    ) -> str:
        s = f'[[case.pool]]\nindex = {index}\nframes = {frames}\nrate = 48000\nchannels = {channels}\ntoken = {token}\nplanes = "{planes}"\n'
        if plane_l is not None:
            s += f"plane_l = 0x{plane_l:X}\nplane_r = 0x{plane_r:X}\n"
        return s

    def case(
        self, name, pools, steps, checks, devices=("dt2", "dn2"), tune=False
    ) -> None:
        """`steps`: (note, vel, params, blocks, trigger); `checks`: (toml lines, channel, first block, end block, triggers before it = 1); a block range is in voice blocks and None is the whole case. The right channel is checked on DT2 only."""
        for device in devices:
            lead = 1 if device == "dn2" else 0
            right = device == "dt2" and any(c[1] == "right" for c in checks)
            label = (
                "left and right"
                if right
                else "left only"
                if device == "dn2"
                else "left"
            )
            t = f'[[case]]\nname = "{name} ({label})"\ndevices = ["{device}"]\ncontext = "friendly"\n'
            if tune and device == "dt2":
                t += "pitch_on_tune = true\n"
            t += (
                f'pool_ctl = "_shot_sample_ctl"\nright = {"true" if right else "false"}\n\n'
                + "\n".join(pools)
                + "\n"
            )
            for note, vel, p, blocks, trigger in steps:
                p = p(device) if callable(p) else p
                t += f"[[case.step]]\nnote = {note}\nvel = {vel}\nparams = {p}\nblocks = {blocks + (lead if trigger else 0)}\n"
                t += f"trigger = {'true' if trigger else 'false'}\n\n"
            for lines, channel, first, end, *trig in checks:
                if channel == "right" and not right:
                    continue
                # DN2 has one silent trig edge block before the audio of each trigger up to the one the check follows
                shift = lead * (trig[0] if trig else 1)
                span = (
                    f"blocks = [{first + shift}, {end + shift}]\n"
                    if first is not None
                    else ""
                )
                ch = 'channel = "right"\n' if channel == "right" else ""
                lines = lines(lead) if callable(lines) else lines
                if (
                    lines is None
                ):  # DN2: the voice is inactive in the trig edge block, so `voice-ends` cannot tell its end
                    continue
                t += f"[[case.check]]\n{lines}\n{span}{ch}\n"
            self.text.append(t)


def generate_playback(out: Path, shot_model, check: bool) -> None:
    """Writes the planes, the tables and `rig/shot-playback.toml` (with --check only compares the planes and the tables)."""
    t = shot_model
    ref = out / "ref"
    ref.mkdir(parents=True, exist_ok=True)

    def plane(fname: str, left: np.ndarray, right: np.ndarray | None = None) -> str:
        data = stereo(left, left if right is None else right)
        path = ref / fname
        if check:
            same = path.is_file() and path.read_bytes() == data
            print(f"{path}: {'same' if same else 'DIFFERENT'}")
            if not same:
                raise SystemExit(1)
        else:
            path.write_bytes(data)
        return f"ref/{fname}"

    def table(fname: str, arr) -> str:
        write(ref / f"{fname}.f32", arr, check)
        return f"ref/{fname}.f32"

    em = Emitter()
    (out / "shot-playback.toml").parent.mkdir(parents=True, exist_ok=True)
    tone_file = plane("gen-tone-6400.i16", tone())

    # pitch: the tone's frequency scales by 2^(semitones / 12); the cases are the octave, the fifth, and two fine tunes. A fine tune is the DN2 module word (units
    # of 3/8 semitone: 171 = +0.2505, -341 = -0.4995) and on DT2 the stock tune word (256 for a semitone: +64, -128), which rides the tune knob (`pitch_on_tune`)
    for tag, note, dn2, dt2 in (
        ("note+12", 72, NEUTRAL, NEUTRAL),
        ("note-12", 48, NEUTRAL, NEUTRAL),
        ("note+7", 67, NEUTRAL, NEUTRAL),
        ("note-7", 53, NEUTRAL, NEUTRAL),
        ("fine+0.25 semitone", 60, NEUTRAL + 171, NEUTRAL + 64),
        ("fine-0.5 semitone", 60, NEUTRAL - 341, NEUTRAL - 128),
        ("note+7 with fine-0.5 semitone", 67, NEUTRAL - 341, NEUTRAL - 128),
    ):
        rates = {"dt2": rate(note, dt2, TUNE_UNIT), "dn2": rate(note, dn2)}
        blocks = int(TONE_FRAMES / rates["dn2"] / 32) - 2
        em.case(
            f"pitch is a frequency ratio: {tag}",
            [em.pool(0, TONE_FRAMES, tone_file)],
            [
                (
                    note,
                    100,
                    lambda device, dn2=dn2, dt2=dt2: params(
                        pitch=dt2 if device == "dt2" else dn2
                    ),
                    blocks,
                    True,
                )
            ],
            [
                (
                    lambda lead, rates=rates: (
                        f'kind = "pitch-hz"\nexpect = {TONE_HZ * rates["dn2" if lead else "dt2"]!r}\ncents = 0.5'
                    ),
                    "left",
                    2,
                    blocks,
                )
            ],
            tune=dt2 != dn2,
        )

    # end: the marker follows the sample in memory (a second pool entry whose planes start where the first one's end); a constant sample, so any bleed is a rise
    n = END_FRAMES
    dc = np.full(n, END_DC, dtype=np.int16)
    marker = np.full(256, MARKER, dtype=np.int16)
    dc_file = plane("gen-dc8192-200.i16", dc)
    marker_file = plane("gen-marker-256.i16", marker)
    want = END_DC / 32768 * GAIN
    for tag, note, pitch, dt2 in (
        ("note+12", 72, NEUTRAL, NEUTRAL),
        ("note+7", 67, NEUTRAL, NEUTRAL),
        ("note+24", 84, NEUTRAL, NEUTRAL),
        ("fine+0.25 semitone", 60, NEUTRAL + 171, NEUTRAL + 64),
        ("fine+0.75 semitone", 60, NEUTRAL + 512, NEUTRAL + 192),
    ):
        r = rate(note, pitch)
        out_frames = int(np.ceil(n / r)) + 1
        last = (
            out_frames // 32
        )  # the block of the end ramp, with a block of margin for the rate of the rig
        blocks = last + 4
        em.case(
            f"the end of the sample at a raised pitch reads no marker: {tag}",
            [
                em.pool(0, n, dc_file),
                em.pool(
                    1,
                    256,
                    marker_file,
                    token=8,
                    plane_l=PLANE_L + 2 * n,
                    plane_r=PLANE_R + 2 * n,
                ),
            ],
            [
                (
                    note,
                    100,
                    lambda device, pitch=pitch, dt2=dt2: params(
                        pitch=dt2 if device == "dt2" else pitch
                    ),
                    blocks,
                    True,
                )
            ],
            [
                (f'kind = "peak"\nmax = {want * 1.0001!r}', "left", 0, blocks),
                (f'kind = "peak"\nmax = {want * 1.0001!r}', "right", 0, blocks),
                ('kind = "peak"\nmax = 0', "left", last + 2, blocks),
                ('kind = "peak"\nmax = 0', "right", last + 2, blocks),
                (
                    lambda lead, last=last: (
                        None
                        if lead
                        else f'kind = "voice-ends"\nafter = 0\nwithin = {last + 2}'
                    ),
                    "left",
                    None,
                    None,
                ),
            ],
            tune=dt2 != pitch,
        )

    # level: the file amplitude times the stock gain, at velocity 127 (the velocity does not scale a sample voice)
    def level(name, left, right, channels, checks_left, checks_right) -> None:
        file = plane(f"gen-{name}.i16", left, right)
        cks = [(c, "left", 1, 6) for c in checks_left] + [
            (c, "right", 1, 6) for c in checks_right
        ]
        em.case(
            f"level at full volume: {name}",
            [em.pool(0, n, file, channels=channels)],
            [(60, 127, params(), 7, True)],
            cks,
        )

    def exact(amplitude: float) -> list[str]:
        v = amplitude / 32768 * GAIN
        return [
            f'kind = "peak"\nmin = {v * 0.999!r}\nmax = {v * 1.001!r}',
            f'kind = "rms"\nmin = {v * 0.999!r}\nmax = {v * 1.001!r}',
        ]

    level(
        "dc-16384-and-8192",
        np.full(n, 16384, np.int16),
        np.full(n, 8192, np.int16),
        2,
        exact(16384),
        exact(8192),
    )
    level(
        "dc-full-scale",
        np.full(n, 32767, np.int16),
        np.full(n, 32767, np.int16),
        2,
        exact(32767),
        exact(32767),
    )
    level(
        "mono-dc-16384-centred",
        np.full(n, 16384, np.int16),
        np.full(n, 16384, np.int16),
        1,
        exact(16384),
        exact(16384),
    )
    tone_amp = TONE_AMP / 32768 * GAIN
    em.case(
        "level at full volume: tone",
        [em.pool(0, TONE_FRAMES, tone_file)],
        [(60, 127, params(), 60, True)],
        [
            (
                f'kind = "tone-fit"\nfreq = {TONE_HZ!r}\namp = {tone_amp!r}\ntol = {tone_amp * 0.002!r}',
                "left",
                2,
                58,
            ),
            (
                f'kind = "tone-fit"\nfreq = {TONE_HZ!r}\namp = {tone_amp!r}\ntol = {tone_amp * 0.002!r}',
                "right",
                2,
                58,
            ),
        ],
    )

    # pair: a second note on a voice that played a first one starts at frame 0 of its own sample on both channels, as a table of the model
    left3, right3 = t.pcm(3), t.pcm(4)
    pcm12 = "ref/pcm-1-2.i16"
    pcm34 = "ref/pcm-3-4.i16"
    for tag, first_mono, second_mono, at in (
        ("stereo over stereo mid-note", False, False, 3),
        ("mono over stereo mid-note", False, True, 3),
        ("stereo over mono mid-note", True, False, 3),
        ("stereo over mono after its end", True, False, 9),
        ("mono over stereo after its end", False, True, 9),
    ):
        nb = 8
        l2, r2 = (left3, left3) if second_mono else (left3, right3)
        wl = t.model(l2, 0, n, 65536, False, nb)
        wr = t.model(r2, 0, n, 65536, False, nb)
        name = tag.replace(" ", "-")
        fl, fr = table(f"pair-{name}-l", wl), table(f"pair-{name}-r", wr)
        pools = [
            em.pool(0, n, pcm12, channels=1 if first_mono else 2),
            em.pool(
                1,
                n,
                pcm34,
                token=8,
                channels=1 if second_mono else 2,
                plane_l=0x200F4000,
                plane_r=0x200FC000,
            ),
        ]
        # the second note is the one trigger after `at` blocks; for DN2 each trigger takes one silent block more
        em.case(
            f"a second note starts at frame 0 on both channels: {tag}",
            pools,
            [(60, 100, params(0), at, True), (60, 100, params(256), nb, True)],
            [
                (
                    f'kind = "matches-table"\nfile = "{fl}"\natol = 0',
                    "left",
                    at,
                    at + nb,
                    2,
                ),
                (
                    f'kind = "matches-table"\nfile = "{fr}"\natol = 0',
                    "right",
                    at,
                    at + nb,
                    2,
                ),
            ],
        )

    header = (
        "# Sample playback of the shot machine on the SHARC-only rig: pitch as a frequency, the end of the sample, the level, and the state of a voice that\n"
        "# plays a second note. Generated by rig_refs_playback.py (tools/devtools/rig_refs.py); the planes and the tables are in ref/gen-* and ref/pair-*.\n"
        "# The peer voice runs this table too (shot-peer-voice.hostc.test.ts).\n\n"
    )
    if not check:
        (out / "shot-playback.toml").write_text(header + "\n".join(em.text))
        print(f"{out / 'shot-playback.toml'}: {len(em.text)} cases")
