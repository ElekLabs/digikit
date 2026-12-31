"""PCM files and tables of the sample playback checks of the shot machine: `gen-*.i16` and `pair-*.f32`.

Called by `generate` of rig_refs_gen.py (run it through tools/devtools/rig_refs.py). Everything here is a generated signal (a pure tone, a constant, a
ramp of marker values, noise of the shared seeds), never a real sample.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

from tools.devtools.rig_refs import write, write_bytes

TONE_FRAMES = 6400
TONE_PERIOD = 64  # 750 Hz at 48 kHz
TONE_AMP = 16000
MARKER = 30000
END_FRAMES = 200
END_DC = 8192


def tone(frames: int = TONE_FRAMES) -> np.ndarray:
    return np.rint(
        TONE_AMP * np.sin(2 * np.pi * np.arange(frames) / TONE_PERIOD)
    ).astype(np.int16)


def generate_playback(ref: Path, shot_model, check: bool) -> None:
    """Writes the PCM files and the tables (with --check only compares them)."""
    t = shot_model
    n = END_FRAMES

    def plane(name: str, left: np.ndarray, right: np.ndarray | None = None) -> None:
        data = np.concatenate([left, left if right is None else right])
        write_bytes(ref / f"gen-{name}.i16", data.astype("<i2").tobytes(), check)

    plane("tone-6400", tone())
    # the end of the sample: a constant sample, and the marker that follows it in memory
    plane("dc8192-200", np.full(n, END_DC, dtype=np.int16))
    plane("marker-256", np.full(256, MARKER, dtype=np.int16))
    # level: two channels with their balance, full scale, and mono
    plane(
        "dc-16384-and-8192",
        np.full(n, 16384, np.int16),
        np.full(n, 8192, np.int16),
    )
    plane("dc-full-scale", np.full(n, 32767, np.int16))
    plane("mono-dc-16384-centred", np.full(n, 16384, np.int16))

    # pair: a second note on a voice that played a first one starts at frame 0 of its own sample on both channels
    left3, right3 = t.pcm(3), t.pcm(4)
    for tag, second_mono in (
        ("stereo over stereo mid-note", False),
        ("mono over stereo mid-note", True),
        ("stereo over mono mid-note", False),
        ("stereo over mono after its end", False),
        ("mono over stereo after its end", True),
    ):
        nb = 8
        l2, r2 = (left3, left3) if second_mono else (left3, right3)
        wl = t.model(l2, 0, n, 65536, False, nb)
        wr = t.model(r2, 0, n, 65536, False, nb)
        name = tag.replace(" ", "-")
        write(ref / f"pair-{name}-l.f32", wl, check)
        write(ref / f"pair-{name}-r.f32", wr, check)
