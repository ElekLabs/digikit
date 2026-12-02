"""Test signals and measures of jrs/xfade's time stretch (numpy only): a synthetic drum break with hits at known frames and a sustained
chord, and what a stretch must keep of them. rig_refs_gen.py asserts them on the model's tables, which the rig compares with the DSP."""

import numpy as np

SR = 48000
# The break: (frame, hit), 15000 frames. The loop [3780, 12756) (STRT 32, LEN 76) starts on the kick and holds three hits.
BREAK_FRAMES = 15000
BREAK_HITS = (
    (0, "hat"),
    (3780, "kick"),
    (6780, "hat"),
    (9780, "snare"),
    (12780, "hat"),
)
CHORD_FRAMES = 16000  # (the rig holds 16384 frames a plane)
CHORD_HZ = (130.81, 164.81, 196.0)
CHORD_PARTIALS = tuple(f * k for f in CHORD_HZ for k in range(1, 5))


def _hit(name, noise):
    """One hit, at most 2880 frames: a kick (a sine sweep 140 to 50 Hz with a 2 ms click), a snare (noise and a 185 Hz tone) or a hat
    (the difference of noise)."""
    t = np.arange(2880) / SR
    if name == "kick":
        phase = 2 * np.pi * np.cumsum(50 + 90 * np.exp(-t / 0.03)) / SR
        y = 0.9 * np.sin(phase) * np.exp(-t / 0.025)
        y[:96] += 0.45 * np.exp(-np.arange(96) / 12.0) * noise[:96]
        return y
    if name == "snare":
        return 0.5 * noise * np.exp(-t / 0.012) + 0.4 * np.sin(
            2 * np.pi * 185 * t
        ) * np.exp(-t / 0.015)
    return 0.25 * np.diff(noise, prepend=0.0) * np.exp(-t / 0.006)


def break_plane():
    """The drum break as PCM16."""
    rng = np.random.RandomState(7)  # the legacy generator: its stream is frozen
    y = np.zeros(BREAK_FRAMES + 2880)
    fade = np.minimum(
        1.0, np.arange(2880, 0, -1) / 480
    )  # the last 10 ms of a hit fall to 0
    for frame, name in BREAK_HITS:
        y[frame : frame + 2880] += _hit(name, rng.uniform(-1, 1, 2880)) * fade
    return np.rint(0.6 * 32767 * y[:BREAK_FRAMES]).astype(np.int16)


# Close pairs (the onset map's wait): a kick 30 ms after a hat and a snare flam (a grace note at a third of the level, 15 ms before).
PAIRS_FRAMES = 16000
PAIRS_HITS = (
    (0, "hat", 1.0),
    (2400, "hat", 1.0),
    (3840, "kick", 1.0),
    (8000, "snare", 0.35),
    (8720, "snare", 1.0),
    (12000, "hat", 1.0),
)


def pairs_plane():
    """The close pairs as PCM16."""
    rng = np.random.RandomState(11)
    y = np.zeros(PAIRS_FRAMES + 2880)
    fade = np.minimum(1.0, np.arange(2880, 0, -1) / 480)
    for frame, name, level in PAIRS_HITS:
        y[frame : frame + 2880] += level * _hit(name, rng.uniform(-1, 1, 2880)) * fade
    return np.rint(0.6 * 32767 * y[:PAIRS_FRAMES]).astype(np.int16)


def chord_plane():
    """An equal-tempered C major triad, four partials a note, as PCM16."""
    t = np.arange(CHORD_FRAMES) / SR
    y = sum(
        np.sin(2 * np.pi * f * k * t + k) / k for f in CHORD_HZ for k in range(1, 5)
    )
    return np.rint(0.5 * 32767 * y / np.max(np.abs(y))).astype(np.int16)


PLUCK_FRAMES = 14400
PLUCK_NOTES = (0, 3600, 7200, 10800)  # (frame of each note)
PLUCK_HZ = (220.0, 261.63, 329.63, 392.0)


def pluck_plane():
    """A plucked line as PCM16: four notes of 15 harmonics that ring over each other (harmonic k decays as exp(-t (2.5 + 0.9 k)), a 1 ms
    attack). A note enters at about the level of the ones still ringing: no sudden rise for a drum detector."""
    rng = np.random.RandomState(5)
    y = np.zeros(PLUCK_FRAMES)
    for frame, f in zip(PLUCK_NOTES, PLUCK_HZ, strict=True):
        t = np.arange(PLUCK_FRAMES - frame) / SR
        phase = rng.uniform(0, 2 * np.pi, 16)
        w = sum(
            np.sin(2 * np.pi * f * k * (1 + 0.0004 * k * k) * t + phase[k])
            / k
            * np.exp(-t * (2.5 + 0.9 * k))
            for k in range(1, 16)
        )
        w[:48] *= np.linspace(0, 1, 48)
        y[frame:] += w
    return np.rint(0.6 * 32767 * y / np.max(np.abs(y))).astype(np.int16)


def sounding(trace):
    """The frame that sounds at each sample, from the model's `trace` (xfade_model.stretch): t once its weight is above a half, or at
    once when it starts at full level; else the head."""
    return np.concatenate(
        [
            np.where((2 * (w - 1) > L) | ((w > 0) & add), t, h) if L else h
            for h, t, w, L, add in trace
        ]
    )


def played(pos, frame, d=1, near=8, far=96):
    """The samples at which the sounding frame runs through a hit's first 2 ms without a jump: from `frame` + `near` up to + `far`
    (d = 1), or in reverse (d = -1) down from + `far` to + `near`. The sample is the one at `frame` + `near`."""
    step = np.abs(np.diff(pos))
    a, b = (frame + near, frame + far) if d > 0 else (frame + far, frame + near)
    found = []
    for i in np.flatnonzero(
        ((pos[:-1] - b) * d < 0) & ((pos[1:] - b) * d >= 0) & (step <= 4)
    ):
        j = i
        while j > 0 and step[j - 1] <= 4 and (pos[j] - a) * d > 0:
            j -= 1
        if (pos[j] - a) * d <= 0:
            found.append(int(j if d > 0 else i))
    return found


def onsets(y):
    """The onsets of a signal: where the energy of its first difference over 1 ms rises 8 dB above the largest of the 10 ms before
    (and is within 45 dB of the loudest), 15 ms after the last one at the earliest. Sample indices."""
    y = np.concatenate([np.zeros(480), np.asarray(y, dtype=np.float64)])
    d = np.diff(y, prepend=0.0)
    e = np.add.reduceat(d * d, np.arange(0, len(d) - 48, 48)) / 48
    e = 10 * np.log10(e + 1e-12)
    floor = np.max(e) - 45
    found, last = [], -100
    for i in range(1, len(e)):
        if e[i] > floor and e[i] > np.max(e[max(0, i - 10) : i]) + 8 and i - last > 15:
            found.append(i * 48 - 480)
            last = i
    return found


def hits(y, expected, plane, gain):
    """What a stretch kept of the hits: `expected` is (output sample, source frame) of each. Returns (missed, extra, the largest
    timing error in ms, the lowest attack in dB: the peak of the 4 ms from the onset against the source's)."""
    found = onsets(y)
    used, errors, attacks = set(), [], []
    for at, frame in expected:
        near = [
            (abs(f - at), k)
            for k, f in enumerate(found)
            if k not in used and abs(f - at) < 720
        ]
        if not near:
            continue
        err, k = min(near)
        used.add(k)
        errors.append(err / 48)
        a = max(found[k], 0)
        out = np.max(np.abs(y[a : a + 192])) / gain
        src = np.max(np.abs(plane[frame : frame + 192].astype(np.float64))) / 32768
        attacks.append(20 * np.log10(out / src))
    return (
        len(expected) - len(used),
        len(found) - len(used),
        max(errors, default=0.0),
        min(attacks, default=0.0),
    )


def ripple_db(y):
    """The envelope ripple of a sustained signal: the largest swing (dB, peak to peak) of its 20 ms RMS level around its 41 ms mean,
    1 ms steps, the first and last 25 ms left out. A stretch that chops (dips or bumps at its splices) shows here."""
    y = np.asarray(y, dtype=np.float64)
    c = np.cumsum(np.concatenate([[0.0], y * y]))
    at = np.arange(1200, len(y) - 1200 - 960, 48)
    level = 10 * np.log10((c[at + 960] - c[at]) / 960 + 1e-12)
    mean = np.convolve(level, np.ones(41) / 41, mode="same")
    r = (level - mean)[41:-41]
    return float(np.max(r) - np.min(r))


def sideband_db(y, partials):
    """The energy of a stationary tone away from its partials (more than 12 Hz off, above 30 Hz) against the whole, in dB: warble, comb
    filtering and buzz at the splice rate."""
    y = np.asarray(y, dtype=np.float64)[2400:-2400]
    s = np.abs(np.fft.rfft(y * np.hanning(len(y)))) ** 2
    f = np.fft.rfftfreq(len(y), 1 / SR)
    keep = np.zeros(len(f), bool)
    for p in partials:
        keep |= np.abs(f - p) < 12
    return float(10 * np.log10(np.sum(s[~keep & (f > 30)]) / np.sum(s) + 1e-12))
