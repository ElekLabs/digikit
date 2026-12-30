"""Write tests/rig/warps.toml and tests/rig/ref/*.f32: the warps of gen/engine.s.in as formulas in float64, against the routine on the rig.
Run: uv run --with numpy python modules/machine/alexdorfler/freewave/tests/gen_warps.py
"""
import os
import sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "gen"))
import gen  # noqa: E402

REF = os.path.join(HERE, "rig", "ref")
BLOCKS, NOTE, POS, TOP = 24, 45, 6502, 32512  # the triangle: no jump of its own
UNI = (1.0, 1.0072, 0.9931)
(SYNC, FAST, SLOW, PWM, ASYM_M, QUANT, _FM, _RM, ASYM_P, FLIP, MIRROR, HARD, SOFT, TUBE, RECT, SELF, LPF, HPF, STOMP, TAPE, ZSQ, DIODE, LFOLD, SFOLD) = range(24)
NAMES = ["sync", "bend-minus", "bend-plus", "pwm", "asym-minus", "quant", "fm", "ring", "asym-plus", "flip", "mirror", "hard", "soft", "tube", "rect", "self", "lpf", "hpf", "stomp", "tape", "zero-square", "diode", "lin-fold", "sine-fold"]


def two(x, m, a, b):
    """A straight line from 0 to a at m, then from a (or 1 - b) on with the slope b / (1 - m)."""
    return x * a / m if x < m else a + (x - m) * b / (1 - m)


def phase(warp, w, x, last):
    if warp == SYNC:
        return x * (1 + 15 * w**3) % 1
    if warp in (FAST, SLOW):
        b = 0.5 + (0.4 if warp == FAST else -0.4) * w
        u = 1 - abs(x - 0.5) * 2
        y = u * b / (u * b + (1 - u) * (1 - b)) / 2
        return y if x < 0.5 else 1 - y
    if warp == PWM:
        return min(x / max(1 - w, 1 / 128), 1)
    if warp in (ASYM_M, ASYM_P):
        return two(x, 0.5 + (0.4 if warp == ASYM_M else -0.4) * w, 0.5, 0.5)
    if warp == MIRROR:
        return two(1 - abs(2 * x - 1), 0.05 + 0.9 * w, 0.5, 0.5)
    if warp == SELF:
        return (x + 0.6 * w * w * last + 1) % 1
    return x


def shape(warp, w, x, v):
    if warp == FLIP:
        return -v if 2 * w - 1 <= x < 2 * w else v
    if warp == HARD:
        return np.clip(v * (1 + 4 * w**3), -1, 1)
    if warp == RECT:
        return -min(abs(v) * (1 + 20 * w * w), 1)
    if warp == SOFT:
        u = min(abs(v) * (1 + 16 * w * w), 1.5)
        return np.sign(v) * (u - max(u - 0.5, 0) ** 2 / 2)
    if warp == TUBE:
        k = 1 - 0.99 * w
        return v / (k + (1 - k) * abs(v))
    if warp == DIODE:
        return v / (1 / (19 + 45 * (w**3 + w**4)) + 1.05 * abs(v))
    if warp in (STOMP, TAPE):
        g = 1 + (7 if warp == STOMP else 3) * w
        t = (0.8 if warp == STOMP else 2 / 3) / g
        knee = 0.8 + (abs(v) - t) * 0.2 / (1 - t) if warp == STOMP else 1 - (1 - abs(v)) ** 2 / (3 * (1 - t) ** 2)
        return np.sign(v) * min(g * abs(v), knee)
    if warp == ZSQ:
        u = min(abs(v) + 0.98 * w, 1.29)
        return (1 if v >= 0 else -1) * (u - max(u - 0.65, 0) ** 2 / (4 * 0.32))
    if warp in (LFOLD, SFOLD):
        c = 25.7 if warp == LFOLD else 9.0
        z = c * np.log(1 + (1 + 2130 * w**3) * abs(v) / c)
        y = 1 - 4 * abs((z + 1) / 4 % 1 - 0.5) if warp == LFOLD else (z if z < 1 else np.cos(np.pi / 2 * (z - 1)))
        return np.sign(v) * y
    return v


def rate(warp, w):
    return {SYNC: 1 + 15 * w**3, PWM: 1 / max(1 - w, 1 / 128), MIRROR: 2}.get(warp, 1 + w)


def voice(warp, word, uni):
    w, pos = word / TOP, POS / TOP * (gen.FRAMES - 1)
    inc = 440 * 2 ** ((NOTE - 69) / 12) / 48000
    n = 0
    while n < 6 and inc * rate(warp, w) > 20000 / gen.H / 48000 * 2**n:
        n += 1
    size, harmonics = gen.LEVELS[n]
    pair = [np.round(gen.level(s, size, harmonics) * 32767) / 32768 for s in gen.frames()[int(pos):int(pos) + 2]]
    wave = np.append(pair[0] + (pair[1] - pair[0]) * (pos - int(pos)), [0, 0])
    wave[size:] = wave[:2]
    phases, last, low = [0.0, 0.31, 0.64], [0.0] * 3, [0.0] * 3
    cut = 1 - np.exp(-2 * np.pi * 2 ** (5.5515 + 9.857 * w) / 48000)
    out, dc, glide = [], 0.0, 0.0
    for _ in range(BLOCKS * 32):
        total = 0.0
        for v in range(3 if uni else 1):
            phases[v] = (phases[v] + inc * UNI[v]) % 1
            x = phases[v]
            at = phase(warp, w, x, last[v]) * size
            i = min(int(at), size)
            last[v] = wave[i] + (wave[i + 1] - wave[i]) * (at - i)
            y = last[v] if warp in (LFOLD, SFOLD) else shape(warp, w, x, last[v])
            if warp in (LPF, HPF):
                low[v] += (y - low[v]) * cut
                y = low[v] if warp == LPF else y - low[v]
            total += y
        if warp in (LFOLD, SFOLD):
            n = 3 if uni else 1
            total = n * shape(warp, w, 0, total / n)
        total = total * (0.56 * 0.85 if uni else 0.85) - dc
        dc += total * 0.0015
        glide += (0.5 * 100 / 127 * 127 * 256 / 32512 - glide) * 0.08
        out.append(total * glide)
    return np.array(out)


def main():
    os.makedirs(REF, exist_ok=True)
    doc = ["# alexdorfler/freewave on the SHARC-only rig, written by tests/gen_warps.py: each warp against its formula in float64.\n"]
    cases = [(m, word, False) for m in range(24) if m not in (QUANT, _FM, _RM) for word in (9000, 19000, 24000 if m == SELF else TOP)] + [(SELF, 9000, True), (MIRROR, 19000, True), (TUBE, TOP, True), (SFOLD, 9000, True), (HPF, 19000, True)]
    for m, word, uni in cases:
        name = f"{'uni-' if uni else ''}{NAMES[m]}-{word // 256}"
        voice(m, word, uni).astype("<f4").tofile(os.path.join(REF, name + ".f32"))
        mode = (m & 7) | (m >> 3) << 4 | uni << 3
        doc.append(f'[[case]]\nname = "the warp matches its formula: {name}"\ndevices = ["dt2"]\n[[case.step]]\nnote = {NOTE}\nvel = 127\n'
                   f"params = {{ tables = 0, position = {POS}, warp = {word}, warp_mode = {mode * 256}, osc_b = 0, noise_sub = 16384 }}\nblocks = {BLOCKS}\n"
                   f'[[case.check]]\nkind = "matches-table"\nfile = "ref/{name}.f32"\natol = {0.005 if m == SELF else 0.01 if m in (LFOLD, SFOLD) else 0.001}\n')
    for m in range(24):
        for uni in (0, 8):
            mode = (m & 7) | (m >> 3) << 4 | uni
            doc.append(f'[[case]]\nname = "{"UNI " if uni else ""}{NAMES[m]}, full warp, all sources: fits the budget"\ndevices = ["dt2"]\n[[case.step]]\nnote = 48\nvel = 127\n'
                       f"params = {{ tables = 2304, position = 23040, warp = {TOP}, warp_mode = {mode * 256}, osc_b = 25600, noise_sub = {TOP} }}\nblocks = 64\n"
                       '[[case.check]]\nkind = "peak"\nblocks = [4, 64]\nmin = 0.05\n[[case.check]]\nkind = "no-clip"\n'
                       '[[case.check]]\nkind = "instructions"\nof = "steady"\nmax = 10730\n')
    with open(os.path.join(HERE, "rig", "warps.toml"), "w") as f:
        f.write("\n".join(doc))


if __name__ == "__main__":
    main()
