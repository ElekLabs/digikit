"""Writes the DSP of Freewave (src/dsp/freewave.s) and the small wave pictures of its page (src/shapes.h) from gen/engine.s.in.

The wavetables are computed here from formulas (no recorded or copied data): 8 tables of 6 frames. A frame is stored once for each octave range
(LEVELS), each level holding only the harmonics that stay below the aliasing limit in its range, as 16-bit samples with two guard samples.

Run from the repository root: uv run --with numpy python modules/machine/alexdorfler/freewave/gen/gen.py
"""
import os
import re
import struct

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
MODULE = os.path.dirname(HERE)
N = 4096
H = 160  # harmonics of level 0
# (samples, harmonics): more samples a harmonic for the higher octaves, where the interpolation's images fold down. The runtime takes a module
# file of at most 128 KiB, which bounds the sum.
LEVELS = [(448, 160), (256, 80), (144, 40), (100, 20), (60, 10), (40, 5), (20, 2)]
FRAMES = 6
PEAK = 0.9
t = np.arange(N) / N
h = np.arange(1, H + 1)


def fx(x):
    return "0x%08x" % struct.unpack("<I", struct.pack("<f", float(x)))[0]


def spec(wave):
    """The first H harmonics of one period (complex), without DC."""
    return np.fft.rfft(wave)[1:H + 1] / (N / 2)


def sines(amps):
    """Harmonics in sine phase."""
    return -1j * np.asarray(amps, dtype=float)


def spread(amps):
    """Harmonics with a quadratic phase: the same for every frame, so morphing stays smooth, and the peaks are lower than in sine phase."""
    return sines(amps) * np.exp(1j * np.pi * (h - 1) ** 2 / 24)


def pulse(width):
    return sines(2 / (np.pi * h) * (1 - np.cos(2 * np.pi * h * width))) + 2 / (np.pi * h) * np.sin(2 * np.pi * h * width)


def basic():
    saw = sines(-((-1.0) ** h) / h)  # from 0 up, the jump in the middle of the period: the warps bend around it
    tri = sines(np.where(h % 2, (-1.0) ** ((h - 1) // 2) / h**2, 0))
    return [sines(h == 1), tri, saw, pulse(0.5), pulse(0.25), pulse(0.08)]


def reso():  # a saw behind a resonant low-pass that opens
    out = []
    for c in (1.2, 3, 7, 16, 36, 80):
        x = h / c
        out.append(sines(1 / h / np.sqrt((1 - x**2) ** 2 + (x / 5) ** 2)))
    return out


def vowel():  # formants (Hz, level) on a 110 Hz pulse: a e i o u a-nasal
    vowels = [((730, 1), (1090, .6), (2440, .25)), ((530, 1), (1840, .5), (2480, .3)), ((270, 1), (2290, .45), (3010, .3)),
              ((570, 1), (840, .7), (2410, .12)), ((300, 1), (870, .4), (2240, .08)), ((250, 1), (1200, .5), (3400, .5))]
    out = []
    for v in vowels:
        f = h * 110.0
        a = sum(g / (1 + ((f - c) / (45 + c * 0.05)) ** 2) for c, g in v) + 0.25 / h**1.5
        out.append(spread(a))
    return out


def organ():
    bars = [{1: 1}, {1: 1, 2: .8}, {1: 1, 2: .7, 3: .7}, {1: .8, 2: .8, 4: .8, 8: .6}, {1: 1, 3: .8, 6: .7, 10: .5, 12: .4},
            {1: 1, 2: .9, 3: .8, 4: .8, 6: .7, 8: .7, 10: .5, 12: .5, 16: .5}]
    return [sines([b.get(int(k), 0) for k in h]) for b in bars]


def fm():  # phase modulation with rising index; the ratio is a whole number, so the period stays one cycle
    return [spec(np.sin(2 * np.pi * t + i * np.sin(2 * np.pi * r * t))) for r, i in ((1, 0.6), (2, 1.2), (3, 1.8), (5, 2.2), (7, 3.0), (11, 4.0))]


def hollow():  # odd harmonics with a notch that moves up
    return [spread(np.where(h % 2, 1 / h**0.8, 0) * np.abs(np.sin(np.pi * h / (2.0 * c)))) for c in (3.5, 5, 8, 13, 21, 34)]


def metal():  # few, wide spaced high harmonics; the phases are a fixed pattern
    rng = np.random.default_rng(7)
    phase = np.exp(2j * np.pi * rng.random(H))
    out = []
    for step, off in ((4, 1), (5, 2), (7, 1), (9, 4), (11, 3), (13, 6)):
        a = np.where((h % step == off) | (h == 1), 1 / h**0.45, 0) * np.exp(-h / 70)
        out.append(a * phase)
    return out


def fold():  # a sine into a wave folder
    return [spec(np.sin(d * np.sin(2 * np.pi * t))) for d in (1.2, 2.2, 3.4, 5.0, 7.0, 9.5)]


# These tables have no harmonic above the 40th (under -110 dB), so they start at level 2. The second lies in the space that the first leaves free.
FIRST = 2
SHORT = ("ORGAN", "FOLD")
TABLES = [("BASIC", basic), ("RESO", reso), ("VOX", vowel), ("ORGAN", organ), ("FM", fm), ("HOLLOW", hollow), ("METAL", metal), ("FOLD", fold)]


def level(s, size, harmonics):
    """One period of `size` samples with the first harmonics; the treble loss of the linear interpolation is made up for."""
    k = h[:harmonics]
    full = np.zeros(size // 2 + 1, dtype=complex)
    full[1:harmonics + 1] = s[:harmonics] / np.sinc(k / size) ** 2
    return np.fft.irfft(full * size / 2, size)


def frames():
    out = []
    for _name, make in TABLES:
        for s in make():
            peak = max(np.abs(level(s, *lv)).max() for lv in LEVELS[:3])
            rms = np.sqrt((np.abs(s) ** 2).sum() / 2)
            s = s * min(PEAK / peak, 0.45 / rms)  # near equal loudness, never over the peak
            out.append(s)
    return out


def main():
    offs = np.cumsum([0] + [size + 2 for size, _ in LEVELS])
    stride, tail = offs[-1], offs[-1] - offs[FIRST]
    assert tail <= offs[FIRST]
    names = [name for name, _ in TABLES]
    place = [name for name in names if name != SHORT[1]]
    data, shapes = np.zeros(len(place) * FRAMES * stride, dtype="<i2"), []
    bases = [(place.index(SHORT[0]) * FRAMES * stride - offs[FIRST]) if name == SHORT[1] else place.index(name) * FRAMES * stride for name in names]
    for i, s in enumerate(frames()):
        name = names[i // FRAMES]
        if name in SHORT:
            assert (np.abs(s[LEVELS[FIRST][1]:]) ** 2).sum() < 1e-11 * (np.abs(s) ** 2).sum(), name
        for n, (size, harmonics) in enumerate(LEVELS):
            if name in SHORT and n < FIRST:
                continue
            w = level(s, size, harmonics)
            q = np.clip(np.round(w * 32767), -32767, 32767).astype("<i2")
            at = bases[i // FRAMES] + i % FRAMES * stride + offs[n]
            data[at:at + size + 2] = np.concatenate([q, q[:2]])
        w = level(s, 64, 21)[::2]
        shapes.append(np.round(w / np.abs(w).max() * 7).astype(int))
    raw = data.tobytes()
    raw += b"\0" * (-len(raw) % 4)
    text = open(os.path.join(HERE, "engine.s.in")).read()
    warps = re.findall(r"//@warp (\w+)\n(.*?)//@end\n", text, flags=re.S)
    text = re.sub(r"//@warp \w+\n.*?//@end\n", "", text, flags=re.S)
    body = re.search(r"//@loop\n(.*?)//@endloop\n", text, flags=re.S)
    loops = ""
    for i, (_name, code) in enumerate(warps):
        code, _, after = code.partition("//@after\n")
        code, _, post = code.partition("//@post\n")
        loop = body.group(1).replace("@WARP@\n", code).replace("@POST@\n", post).replace("@AFTER@\n", after).replace("@I@", str(i))
        pick = re.compile(r"//@if RM\n(.*?)//@fi\n", re.S)
        loop = pick.sub(r"\1" if _name == "RM" else "", loop)
        loops += loop
    text = text.replace(body.group(0), loops)
    read = re.search(r"//@read\n(.*?)//@end\n", text, flags=re.S)  # the table read, written out at each place
    text = text.replace(read.group(0), "")
    text = re.sub(r" *FW_READ\((\w+), (\w+)\);\n", lambda m: read.group(1).replace("@TAB@", m.group(1)).replace("@LEN@", m.group(2)), text)
    subs = {"STRIDE": str(offs[-1]), "STRIDE1": str(offs[-1] - 1), "FRAMEBYTES": str(offs[-1] * 2), "BASES": ", ".join(f"0x{int(b) * 2 & 0xffffffff:x}" for b in bases),
            "FIRST": ", ".join(str(FIRST if name in SHORT else 0) for name in names),
            "OFFS": ", ".join(str(int(o) * 2) for o in offs[:-1]), "LENS": ", ".join(fx(size) for size, _ in LEVELS),
            "SPAN": str(FRAMES - 1), "LASTFRAME": str(FRAMES - 2), "TOPINC": repr(20000 / H / 48000),
            "TABLES": ".PKHEX _fw_tables, " + raw.hex() + ";"}
    for k, v in subs.items():
        text = text.replace(f"@{k}@", v)
    text = re.sub(r"@f\(((?:[^()]|\([^()]*\))*)\)", lambda m: fx(eval(m.group(1))), text)
    assert "@" not in text, re.findall(r"@\w+", text)
    with open(os.path.join(MODULE, "src", "dsp", "freewave.s"), "w") as f:
        f.write("// Generated by gen/gen.py: do not edit, edit gen/engine.s.in.\n" + text)
    rows = ",\n".join("    {" + ", ".join(str(v) for v in s) + "}" for s in shapes)
    with open(os.path.join(MODULE, "src", "shapes.h"), "w") as f:
        f.write("/* Generated by gen/gen.py: one period of each wavetable frame in 32 steps, -7 to 7, for the page's picture. */\n#pragma once\n"
                f"static const int8_t shapes[{len(shapes)}][32] = {{\n{rows}}};\n")
    print(f"{len(raw)} bytes of tables, frame stride {offs[-1]} samples")


if __name__ == "__main__":
    main()
