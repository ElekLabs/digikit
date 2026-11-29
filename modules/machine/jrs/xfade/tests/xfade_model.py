"""float32 model of jrs/xfade's reader: digikit's SHOT machine's stereo PCM16 reader (tests/shot_model.py there) plus the REV.L and FWD.L crossfades.
It generates the reference tables of tests/rig/xfade.toml (rig_refs_gen.py); the checks run on the SHARC-only rig."""

import numpy as np
from support.sample_pool import pcm

FRAMES = 200
RATE_HZ = 48000
TOKEN = 7
REV, REV_L, FWD_L, FWD = (mode << 8 for mode in range(4))  # the PLAY word: mode * 256
STOCK_GAIN = np.uint32(0x3ECF1AA0).view(np.float32)  # DK_SAMPLE_STOCK_GAIN
THIRD = np.uint32(0x3EAAAAAB).view(np.float32)  # 1 / 3
LEFT, RIGHT = pcm(1), pcm(2)


def frames_of(word, frames=FRAMES):
    f = np.float32(np.float32(word) * np.float32(frames)) * np.float32(1 / 32512)
    return min(int(np.rint(f)), frames)


def xfade_of(word, start, end, reverse=False, frames=FRAMES):
    """Crossfade frames: round(XFD * L / 65024), at most the fade-in audio there is: the START frames before the region (FWD.L) or the
    frames - 1 - END after it (REV.L). Only for regions with that much audio outside (`loop`, `loop_rev`); the DSP's rule for less is
    `loop_moving`'s."""
    f = np.float32(np.float32(word) * np.float32(end - start)) * np.float32(1 / 65024)
    return max(0, min(int(np.rint(f)), frames - 1 - end if reverse else start))


def rate_of(note, src_rate=RATE_HZ):
    return round(src_rate / 48000 * 2 ** ((note - 60) / 12) * 65536)


def loop(plane, start, end, rate, blocks, xf=0):
    """A FWD.L voice over [start, end) at a constant Q16.16 rate: the reader's linear interpolation (a forward cursor at end - 1
    interpolates toward start), a wrap by the region length, and in the last `xf` frames before end the frames before start
    fading in: out = A + g (B - A), B at the cursor minus the region length, g = (index - (end - xf) + frac) / xf. Times the stock gain."""
    out = np.zeros(32 * blocks, dtype=np.float32)
    length = end - start
    zone = end - xf
    inv = np.float32(1) / np.float32(xf) if xf else np.float32(0)
    pos = start * 65536
    for n in range(32 * blocks):
        index, frac = divmod(pos, 65536)
        f = np.float32(frac / 65536)

        def at(i, j, f=f):
            a = np.float32(plane[i] / 32768)
            b = np.float32(plane[j] / 32768)
            return np.float32(a + np.float32(f * np.float32(b - a)))

        v = at(index, start if index + 1 >= end else index + 1)
        if xf and index >= zone:
            g = np.float32(np.float32(np.float32(index - zone) + f) * inv)
            p = index - length
            b = at(p, p + 1)
            v = np.float32(v + np.float32(np.float32(b - v) * g))
        out[n] = np.float32(v * STOCK_GAIN)
        pos += rate
        if pos >= end * 65536:
            pos -= length * 65536
    return out


def loop_rev(plane, start, end, rate, blocks, xf=0):
    """A REV.L voice over [start, end) from end - 1 at the Q16.16 rate `rate` (positive; the cursor runs down): the reader's interpolation
    toward index + 1 (end - 1 clamped), a wrap below start by the region length, and in the first `xf` frames of the region the frames from
    end on fading in: out = A + g (B - A), B at the cursor plus the region length, g = (index + frac - (start + xf)) * -(1 / xf). Times the
    stock gain."""
    out = np.zeros(32 * blocks, dtype=np.float32)
    length = end - start
    zone = start + xf
    k = -(np.float32(1) / np.float32(xf)) if xf else np.float32(0)
    pos = (end - 1) * 65536
    for n in range(32 * blocks):
        index, frac = divmod(pos, 65536)
        f = np.float32(frac / 65536)

        def at(i, j, f=f):
            a = np.float32(plane[i] / 32768)
            b = np.float32(plane[j] / 32768)
            return np.float32(a + np.float32(f * np.float32(b - a)))

        v = at(index, min(index + 1, end - 1))
        if xf and index < zone:
            g = np.float32(np.float32(np.float32(index - zone) + f) * k)
            q = index + length
            b = at(q, q + 1)
            v = np.float32(v + np.float32(np.float32(b - v) * g))
        out[n] = np.float32(v * STOCK_GAIN)
        pos -= rate
        if pos < start * 65536:
            pos += length * 65536
    return out


def loop_moving(plane, words, rate, reverse=False):
    """A FWD.L (REV.L with `reverse`) voice whose START, LEN and XFD words change from block to block (`words`: one (START, LEN, XFD) per
    block), as the DSP latches them. A loop cycle runs from one wrap to the next. At its first block (the note's first block, and the block
    after a wrap) the kernel range becomes [min(S, c), max(E, c + 1)) with S, E the live frames and c the cursor index, so the cursor
    carries on where it is (after a wrap, once the cursor is out of the old zone: a short loop at a high rate can wrap into it); X = round(XFD * (E - S) / 65024), at most the fade-in audio (S frames before the range forward, frames - 1 - E
    after it in reverse; where that is short, up to a third of the frames from the far end, taken from the range's head) and at most what
    keeps the zone clear of the cursor. The wrap target (START forward, END in reverse) is taken
    from the live S (E) in the first block that can reach the zone, clamped so that the cursor stays inside and the fade-in audio exists
    (X = 0 reads none: a REV.L loop to the sample's end keeps the last frame, as `loop_rev`).
    The end, X and the target hold until the wrap, so the zone always reads one region. The reader, wrap and crossfade are those of
    `loop` and `loop_rev`. Times the stock gain."""
    frames = len(plane)
    out = np.zeros(32 * len(words), dtype=np.float32)
    s0 = frames_of(words[0][0], frames)
    e0 = frames_of(words[0][0] + words[0][1], frames)
    pos = (e0 - 1 if reverse else s0) * 65536
    step = -rate if reverse else rate
    new_cycle, wrapped, target = True, False, False
    lo = hi = x = 0

    def at(i, j, f):
        a = np.float32(plane[i] / 32768)
        b = np.float32(plane[j] / 32768)
        return np.float32(a + np.float32(f * np.float32(b - a)))

    for k, (sw, lw, xw) in enumerate(words):
        c = pos >> 16
        s, e = frames_of(sw, frames), frames_of(sw + lw, frames)
        if wrapped and (c >= lo + x if reverse else c < hi - x):
            new_cycle = True
        if new_cycle:
            new_cycle, wrapped, target = False, False, False
            lo, hi = min(s, c), max(e, c + 1)
            f = np.float32(
                np.float32(np.float32(xw) * np.float32(e - s)) * np.float32(1 / 65024)
            )
            x = int(np.rint(f))
            # The fade-in audio: the frames outside the range, or, where there are fewer than X (STRT near 0 forward, the end near the
            # sample's end in reverse), the head of the range itself; the wrap target then moves in by X, so at most a third of the
            # frames up to the far end, which keeps the zone at most half the loop that plays.
            if reverse:
                third = int(np.rint(np.float32(np.float32(frames - 1 - lo) * THIRD)))
                room = min(max(frames - 1 - hi, third), c - lo)
            else:
                third = int(np.rint(np.float32(np.float32(hi) * THIRD)))
                room = min(max(lo, third), hi - c - 1)
            x = max(min(x, room), 0)
        if not target:
            reach = rate >> 11
            if reverse and c - reach - 1 < lo + x:
                hi, target = (
                    min(max(e, c + 1, lo + 2), frames - 1 - x if x else frames),
                    True,
                )
            elif not reverse and c + reach + 1 >= hi - x:
                lo, target = max(min(s, c, hi - 2), x), True
        length = hi - lo
        inv = np.float32(1) / np.float32(x) if x else np.float32(0)
        first = pos
        for n in range(32):
            index, frac = divmod(pos, 65536)
            f = np.float32(frac / 65536)
            if reverse:
                v = at(index, min(index + 1, hi - 1), f)
                zone = lo + x
                if x and index < zone:
                    g = np.float32(np.float32(np.float32(index - zone) + f) * -inv)
                    q = index + length
                    v = np.float32(v + np.float32(np.float32(at(q, q + 1, f) - v) * g))
            else:
                v = at(index, lo if index + 1 >= hi else index + 1, f)
                zone = hi - x
                if x and index >= zone:
                    g = np.float32(np.float32(np.float32(index - zone) + f) * inv)
                    p = index - length
                    v = np.float32(v + np.float32(np.float32(at(p, p + 1, f) - v) * g))
            out[32 * k + n] = np.float32(v * STOCK_GAIN)
            pos += step
            if not reverse and pos >= hi * 65536:
                pos -= length * 65536
            if reverse and pos < lo * 65536:
                pos += length * 65536
        wrapped = wrapped or pos != first + 32 * step
    return out


def max_step(x):
    """The largest sample-to-sample change of a signal."""
    return float(np.max(np.abs(np.diff(np.asarray(x, dtype=np.float64)))))


GRAIN = 1024  # XFADE_GRAIN: the splice length in output samples (half a Hann grain)
DRIFT = 512  # XFADE_DRIFT: the head's distance from the grid that starts a splice
POINTS, GAP, REACH, STEP, COUNT = (
    16,
    8,
    64,
    8,
    17,
)  # XFADE_SEARCH_*: the similarity search of a splice
OFF = (
    POINTS - 1
) * GAP  # XFADE_SEARCH_OFF: in reverse the compared segments end at the cursors
STOCK_STEP = np.uint32(0x3C55C8E7).view(np.float32)  # the end ramp step, G / 31
F32 = np.float32


def f32_bits(bits):
    return np.uint32(bits).view(np.float32)


# The raised cosine of a splice: 1/2 + y (b1 + y2 (b3 + y2 (b5 + y2 b7))), y = x - 1/2 (src/dsp/xfade.s)
B1, B3, B5, B7 = (f32_bits(b) for b in (0x3FC90FDB, 0xC0255DE7, 0x3FA335E3, 0xBE996966))


def dv_exp2(x):
    """core/dsp-voice's _dv_exp2 in float32: a degree-5 polynomial of 2^f on [0, 1) and the scale by 2^floor."""
    x = F32(F32(x) + F32(64))
    n = int(np.trunc(x))
    f = F32(x - F32(n))
    p = f32_bits(0x3AF61942)
    for c in (0x3C1347F4, 0x3D64AA27, 0x3E75EAD4, 0x3F31727B, 0x3F7FFFFF):
        p = F32(F32(p * f) + f32_bits(c))
    return F32(np.ldexp(p, n - 64))


def speed_rate(speed_unit, src_rate=RATE_HZ):
    """The grid rate (Q16.16) of SPEED unit 64 + v: srcrate * 65536 / 48000 * 2^(v / 32), as the DSP rounds it."""
    e = dv_exp2(F32(F32((speed_unit - 64) * 256) * F32(1 / 8192)))
    g = F32(F32(F32(src_rate) * f32_bits(0x3FAEC33E)) * e)
    return int(np.rint(g))


def sine_plane(frames, period, amp=16000):
    return np.rint(amp * np.sin(2 * np.pi * np.arange(frames) / period)).astype(
        np.int16
    )


def window(n):
    """The splice weight of the new cursor at its n-th sample (n = 1 .. GRAIN)."""
    y = F32(F32(F32(n - 1) * F32(1 / GRAIN)) - F32(0.5))
    y2 = F32(y * y)
    p = F32(B7 * y2)
    for b in (B5, B3):
        p = F32(F32(p + b) * y2)
    p = F32(F32(p + B1) * y)
    return F32(p + F32(0.5))


def search(plane, h, g, reverse, clo, chi):
    """The splice search: where t starts (an index), from the head index h and the grid index g."""
    frames = len(plane)
    off = OFF if reverse else 0
    best_c = g - off
    last = frames - (OFF + 1)
    if last >= 0:
        r = min(max(h - off, 0), last)
        ref = [F32(plane[r + j * GAP]) for j in range(POINTS)]
        best = F32(-np.inf)
        c = best_c - REACH
        for _ in range(COUNT):
            if 0 <= c <= last:
                acc = F32(0)
                for j in range(POINTS):
                    acc = F32(acc + F32(F32(plane[c + j * GAP]) * ref[j]))
                if acc > best:
                    best, best_c = acc, c
            c += STEP
    return min(max(best_c + off, clo), chi)


def stretch(plane, lo, hi, rh, rg, blocks, loop=False, first=None, splices=None):
    """The time stretch (SPEED not 0): a grid cursor at rate `rg` and a read head at rate `rh` (Q16.16, signed) from `first` (default: lo
    forward, hi - 1 in reverse). When the head is more than DRIFT frames off the grid, out of [lo, hi) or past `edge` (a splice's reach before the
    bound it runs to), the search places a splice cursor (around a loop's grid one loop length back when it is past `edge2`, two reaches before the bound)
    near the grid that fades in over GRAIN samples with the raised cosine while the head fades out; then it is the head. The grid ends a
    one-shot when it leaves [lo, hi) (the rest of the block is silent, the block ramps down) and wraps by the region length in a loop. The read
    cursors are clamped to [lo, hi - 1] in a one-shot and to the sample in a loop. Times the stock gain. `splices` collects the sample index of
    each splice start."""
    frames = len(plane)
    out = np.zeros(32 * blocks, dtype=np.float32)
    reverse = rh < 0
    wrap = hi - lo if loop else 0
    clo, chi = (0, frames - 1) if loop else (lo, hi - 1)
    if first is None:
        first = hi - 1 if reverse else lo
    h = g = first << 16
    t, n, ending, done = 0, 0, None, False
    reach = (abs(rh) >> 6) + (
        abs(rh) >> 11
    )  # XFADE_GRAIN + 32 samples at the head's rate
    edge = clo + reach if reverse else chi - reach
    edge2 = clo + 2 * reach if reverse else chi - 2 * reach

    def clamp(pos):
        i = min(max(pos >> 16, clo), chi)
        return (i << 16) | (pos & 0xFFFF)

    def ranged(pos):
        i, f = pos >> 16, pos & 0xFFFF
        if i >= hi:
            i -= wrap
        if i < lo:
            i += wrap
        return (min(max(i, lo), hi - 1) << 16) | f

    def read(pos):
        i, f = pos >> 16, pos & 0xFFFF
        a = F32(F32(plane[i]) / F32(32768))
        b = F32(F32(plane[min(i + 1, chi)]) / F32(32768))
        return F32(a + F32(F32(b - a) * F32(f / 65536)))

    for k in range(32 * blocks):
        if done:
            break
        if (
            k % 32 == 0
            and n == 0
            and (
                abs((h >> 16) - (g >> 16)) > DRIFT
                or not lo <= h >> 16 < hi
                or ((h >> 16) - edge) * (-1 if reverse else 1) >= 0
            )
        ):
            gs = g >> 16
            if wrap and (gs - edge2) * (-1 if reverse else 1) >= 0:
                gs = min(max(gs + wrap if reverse else gs - wrap, clo), chi)
            t = (search(plane, h >> 16, gs, reverse, clo, chi) << 16) | (h & 0xFFFF)
            n = 1
            if splices is not None:
                splices.append(k)
        y = read(h)
        if n:
            w = window(n)
            y = F32(F32(F32(read(t) - y) * w) + y)
            t = clamp(t + rh)
            n += 1
            if n > GRAIN:
                h, n = t, 0
            else:
                h = clamp(h + rh)
        else:
            h = clamp(h + rh)
        out[k] = y
        g += rg
        if wrap:
            g = ranged(g)
        elif not lo <= g >> 16 < hi:
            done, ending = True, k // 32
    for b in range(blocks):
        gain, step = STOCK_GAIN, STOCK_STEP if b == ending else F32(0)
        for k in range(32):
            out[b * 32 + k] = F32(out[b * 32 + k] * gain)
            gain = F32(gain - step)
    return out
