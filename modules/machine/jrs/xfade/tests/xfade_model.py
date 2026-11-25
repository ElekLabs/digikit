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
    from the live S (E) in the first block that can reach the zone, clamped so that the cursor stays inside and the fade-in audio exists.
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
                hi, target = min(max(e, c + 1, lo + 2), frames - 1 - x), True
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


GRAIN = 1024  # XFADE_GRAIN: the drift that starts a splice, and the splice length in output samples
STOCK_STEP = np.uint32(0x3C55C8E7).view(np.float32)  # the end ramp step, G / 31


def sine_plane(frames, period):
    return np.rint(16000 * np.sin(2 * np.pi * np.arange(frames) / period)).astype(
        np.int16
    )


def stretch(plane, lo, hi, rh, rg, blocks, loop=False, forward=True):
    """The stretch reader (PLAY 4 .. 7): a grid cursor at rate `rg` and a read head at rate `rh` (Q16.16, signed) from the first frame.
    When the head is more than GRAIN frames off the grid (whole frames), a splice cursor starts on the grid and fades in over GRAIN
    samples with w = x x (3 - 2 x), x = n / GRAIN; then it is the head. A loop wraps every cursor by the region length; a one-shot clamps
    the head and the splice cursor to [lo, hi - 1] and ends when the grid leaves [lo, hi) (the rest of the block is silent, the block
    ramps down). Times the stock gain."""
    out = np.zeros(32 * blocks, dtype=np.float32)
    wrap = hi - lo if loop else 0
    nbw = lo if loop and forward else hi - 1
    first = lo if forward else hi - 1
    h = g = first * 65536
    t, n, ending, done = 0, 0, None, False
    inv = np.float32(1 / GRAIN)

    def ranged(pos):
        i, f = pos >> 16, pos & 0xFFFF
        if i >= hi:
            i -= wrap
        if i < lo:
            i += wrap
        return (min(max(i, lo), hi - 1) << 16) | f

    def read(pos):
        i, f = pos >> 16, pos & 0xFFFF
        nb = i + 1 if i + 1 < hi else nbw
        fr = np.float32(f / 65536)
        a = np.float32(plane[i] / 32768)
        b = np.float32(plane[nb] / 32768)
        return np.float32(a + np.float32(np.float32(b - a) * fr))

    for k in range(32 * blocks):
        if done:
            break
        if n == 0 and abs((h >> 16) - (g >> 16)) > GRAIN:
            t, n = g, 1
        y = read(h)
        if n:
            x = np.float32(np.float32(n - 1) * inv)
            w = np.float32(
                np.float32(x * x) * np.float32(np.float32(3) - np.float32(x + x))
            )
            y = np.float32(y + np.float32(np.float32(read(t) - y) * w))
            t = ranged(t + rh)
            n += 1
            if n > GRAIN:
                h, n = t, 0
            else:
                h = ranged(h + rh)
        else:
            h = ranged(h + rh)
        out[k] = y
        g += rg
        if wrap:
            g = ranged(g)
        elif not lo <= g >> 16 < hi:
            done, ending = True, k // 32
    for b in range(blocks):
        gain, step = STOCK_GAIN, STOCK_STEP if b == ending else np.float32(0)
        for k in range(32):
            out[b * 32 + k] = np.float32(out[b * 32 + k] * gain)
            gain = np.float32(gain - step)
    return out
