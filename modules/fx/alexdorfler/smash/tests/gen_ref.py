"""Write tests/rig/ref/*.f32 and tests/rig/smash.toml: the formulas of src/dsp/smash.s in float64 against the routine on the FX rig.
Run: uv run --with numpy python modules/fx/alexdorfler/smash/tests/gen_ref.py
"""
import os
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.join(HERE, "rig", "ref")
BLOCKS = 60
DRY = 2  # the first blocks: the routine clears its delay lines and passes the input
N = BLOCKS * 32
FS = 48000.0
(OFF, GAIN, SOFT, HARD, FUZZ, HALF, FULL, PHASE, FLANG, FLANGW, RING, RINGW, FILTER) = range(13)


def svf(x, f, k):
    g = np.tan(np.pi * f / FS)
    a1 = 1 / (1 + g * (g + k))
    a2, a3 = g * a1, g * g * a1
    s1 = s2 = 0.0
    low, band = np.empty_like(x), np.empty_like(x)
    for i, v in enumerate(x):
        v3 = v - s2
        v1 = a1 * s1 + a2 * v3
        v2 = s2 + a2 * s1 + a3 * v3
        s1, s2 = 2 * v1 - s1, 2 * v2 - s2
        low[i], band[i] = v2, v1
    return low, band, x - k * band - low


def flanger(x, a, wet):
    line = np.zeros(1024)
    out = np.empty_like(x)
    fb, phase, last = 0.0, 0.0, None
    for b in range(0, len(x), 32):
        phase += 2 * 0.2 * 32 / FS
        target = 47 + (6.3 + 659.4 * a) * np.sin(np.pi * phase / 2) ** 2
        last = target if last is None else last
        for j in range(32):
            i = b + j
            d = last + (target - last) * (j + 1) / 32
            line[i % 1024] = x[i] - 0.8 * fb
            k = int(d)
            y0, y1 = line[(i - k) % 1024], line[(i - k - 1) % 1024]
            fb = y0 + (y1 - y0) * (d - k)
            out[i] = x[i] * (1 - wet) + fb * wet
        last = target
    return out


def slot(x, t, a):
    if t == OFF:
        return x
    if t == GAIN:
        return x * 10 ** ((48 * a - 24) / 20)
    if t == SOFT:
        u = x / (1 - a / 2)
        return u / (1 + np.abs(u))
    c = 0.5 - 0.4 * np.sqrt(a)
    if t == HARD:
        return np.clip(x, -c, c)
    if t == FUZZ:
        return np.clip(x, -c / 2, c)
    if t in (HALF, FULL):
        return np.where(x < 0, x * (1 - a * (1 if t == HALF else 2)), x)
    if t == PHASE:
        return 0.5 * np.sin(2 * np.pi * (1 + 24 * a * a) * x)
    if t in (FLANG, FLANGW):
        return flanger(x, a, 0.5 if t == FLANG else 1.0)
    if t in (RING, RINGW):
        c = np.sin(2 * np.pi * (np.arange(len(x)) + 1) / np.round(FS / (111.4 + 1003 * a * a)))
        return x * c if t == RINGW else x * (0.5 + 0.5 * c)
    return svf(x, 20 * 1000**a, (2, 1 / 3, 0.1)[(t - FILTER) % 3])[(t - FILTER) // 3]


def effect(x, slots, band):
    return np.concatenate([x[: DRY * 32], wet(x[DRY * 32 :], slots, band)])


def wet(x, slots, band):
    x = 2 * x  # 0.5 is full scale on the master, 1.0 in the formulas
    rest = np.zeros_like(x)
    w = x
    if band:
        low, high = svf(x, 264, 2**0.5)[0], svf(x, 5000, 2**0.5)[2]
        w = (low, x - low - high, high)[band - 1]
        rest = x - w
    for t, a in slots:
        w = slot(w, t, a)
    w = w + rest
    out, y, last = np.empty_like(w), 0.0, 0.0
    for i, v in enumerate(w):
        y = 0.995 * (y + v - last)
        last = v
        out[i] = y
    return np.clip(out, -15.8, 15.8) / 2


def save(name, left, right):
    both = np.stack([left.reshape(-1, 32), right.reshape(-1, 32)], 1)
    both.astype("<f4").tofile(os.path.join(REF, name))


CASES = [
    ("off", [], 0), ("gain-up", [(GAIN, 0.7)], 0), ("soft", [(SOFT, 0.6)], 0), ("knob-12", [(SOFT, 0.6)], 0), ("hard", [(HARD, 0.6)], 0), ("hard-0", [(HARD, 0.0)], 0),
    ("fuzz", [(FUZZ, 0.6)], 0), ("half", [(HALF, 0.6)], 0), ("full", [(FULL, 0.9)], 0), ("phase", [(PHASE, 0.3)], 0),
    ("phase-1", [(PHASE, 1.0)], 0), ("flanger", [(FLANG, 0.5)], 0), ("flanger-wet", [(FLANGW, 1.0)], 0), ("ring", [(RING, 0.2)], 0),
    ("ring-wet", [(RINGW, 0.9)], 0), ("lpf", [(12, 0.55)], 0), ("lpf-res", [(13, 0.55)], 0), ("lpf-peak", [(14, 0.4)], 0), ("bpf", [(15, 0.5)], 0),
    ("bpf-res", [(16, 0.7)], 0), ("hpf", [(18, 0.4)], 0), ("hpf-peak", [(20, 1.0)], 0), ("hard-lpf-soft", [(HARD, 0.5), (13, 0.6), (SOFT, 0.4)], 0),
    ("flangers-in-all-slots", [(FLANGW, 0.2), (FLANGW, 0.6), (FLANG, 0.9)], 0), ("low-hard", [(HARD, 0.8)], 1), ("mid-fuzz", [(FUZZ, 0.8)], 2),
    ("high-full", [(FULL, 0.8)], 3),
]


def main():
    os.makedirs(REF, exist_ok=True)
    t = np.arange(N) / FS
    rng = np.random.default_rng(3)
    left = 0.35 * np.sin(2 * np.pi * 110 * t) + 0.2 * np.sin(2 * np.pi * 1730 * t) + 0.1 * rng.uniform(-1, 1, N)
    right = 0.5 * np.sin(2 * np.pi * 233 * t) + 0.1 * rng.uniform(-1, 1, N)
    left, right = (c.astype(np.float32).astype(float) for c in (left, right))
    save("in.f32", left, right)
    doc = ["# alexdorfler/smash on the FX rig, written by tests/gen_ref.py: the routine against the formulas in float64.",
           "# params_f32 = [FX1, AMT1, FX2, AMT2, FX3, AMT3, BAND]; a type n is n + 0.5 (src/smash.h), an amount 0 .. 1.\n"]
    for name, slots, band in CASES:
        save(f"{name}.f32", effect(left, slots, band), effect(right, slots, band))
        full = slots + [(OFF, 0.0)] * (3 - len(slots))
        # knob 12 of 127 comes out just below 2
        at = -2e-7 if name == "knob-12" else 0.5
        params = ", ".join(str(v) for t, a in full for v in (t + at if t else 0.5, a)) + f", {band + 0.5}"
        doc.append(f'[[case]]\nname = "the routine matches the model: {name}"\n\n[case.input]\nkind = "table"\nfile = "ref/in.f32"\n\n[[case.step]]\n'
                   f'params_f32 = [{params}]\nblocks = {BLOCKS}\n\n[[case.check]]\nkind = "matches-table"\nfile = "ref/{name}.f32"\n'
                   f'channel = "both"\natol = {"3e-4" if len(slots) > 2 and slots[0][0] == FLANGW else "1e-4" if any(t in (PHASE, FLANG, FLANGW, RING, RINGW) or t >= FILTER for t, _ in slots) else "5e-6"}\n')
    with open(os.path.join(HERE, "rig", "smash.toml"), "w") as f:
        f.write("\n".join(doc))


main()
