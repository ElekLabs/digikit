"""Numerical reference for a loop with its own first frame or a fade in the fine reader: sdk/dsp/sample/loop_fade.inc (which
loop and fade a block plays), loop_curve.inc and loop_reads.inc (the reads). Positions are Python integers in 1/2^32 frames."""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np

FRAME = 1 << 32
ONE_Q31 = 0x7FFFFFFF
# equal power: b = 4 (sqrt(1/2) - 1/2), as sdk/dsp/sample/loop_curve.inc has it
BEND = 0x6A09E668
# a longer loop does not fit the window of sinc6_window.inc with the frames beside it
SHORT = 256 - 5


def signed(value):
    """`value` as a 32-bit register holds it."""
    return ((int(value) + (1 << 31)) & 0xFFFFFFFF) - (1 << 31)


def mulhi(a, b):
    """Rn = Rx * Ry (SSF)."""
    return signed((signed(a) * signed(b)) >> 31)


def mixed(a, weight_a, b, weight_b):
    """MRF = a * wa (SSF); MRF = MRF + b * wb (SSFR); MR1F."""
    total = 2 * (int(a) * weight_a + int(b) * weight_b)
    return signed((total + (1 << 31)) >> 32)


def fade_step(fade):
    """What a frame of a fade adds to t (Q31): a little short, so that the rounding of the curve cannot reach 1."""
    q = ONE_Q31 // fade if fade else ONE_Q31
    return q - (q >> 15)


def weights(t, h, step):
    """The weights (out, in) of step `step` from the place t in the fade, t going on by h: two quadratics."""
    t, h = signed(t), signed(h)
    hh = mulhi(h, h)
    u = mulhi(mulhi(t, ONE_Q31 - t), BEND)
    d = mulhi(signed(h - 2 * mulhi(t, h) - hh), BEND)
    dd = -2 * mulhi(hh, BEND)
    curve = u + step * d + step * (step - 1) // 2 * dd
    return signed(ONE_Q31 - t - step * h + curve), signed(t + step * h + curve)


@dataclass(frozen=True)
class Loop:
    """The loop and fade in force."""

    first: int = 0
    end: int = 0
    fade: int = 0
    step: int = 0  # fade_step(fade)


def take(cursor, asked_first, asked_fade, held: Loop, fresh: bool):
    """(first frame of this block's loop, the loop in force after it, its fade and step)."""
    if not (asked_first or asked_fade or held.fade):
        return cursor.start, held, Loop(cursor.start, cursor.end)
    looping = cursor.done & 2
    first = max(asked_first if looping else cursor.start, cursor.start)
    fade = asked_fade if looping else 0
    # no more than the loop, and forwards no more than the frames before it
    fade = max(0, min(fade, cursor.end - first))
    if cursor.rate >= 0:
        fade = min(fade, first)
    new = fresh or (first, cursor.end) != (held.first, held.end)
    if not new and fade != held.fade:
        travel = (abs(cursor.rate) >> 11) + 8
        widest = max(fade, held.fade)
        if travel >= cursor.end - first:
            new = True
        elif cursor.rate >= 0:
            new = cursor.index + travel < cursor.end - widest
        else:
            new = cursor.index - travel >= first + widest
    if new:
        held = Loop(first, cursor.end, fade, fade_step(fade))
    return first, held, held


def straight(table, planes, at, step, count, lo, hi):
    """`count` reads with every frame outside [lo, hi) read as the nearest inside."""
    index = (at + step * np.arange(count, dtype=object)) if count else []
    out = np.zeros((count, 2), np.int64)
    for n, position in enumerate(index):
        frame, fraction = divmod(int(position), FRAME)
        rows = table[fraction >> 24]
        taps = np.clip(np.arange(frame - 2, frame + 4), lo, hi - 1)
        for channel in range(2):
            out[n, channel] = int((rows * planes[channel][taps].astype(np.int64)).sum())
    return out


def count_before(at, step, left, bound):
    """The reads from `at` that lie, one after the other, below the frame `bound` (backwards: at or above it)."""
    count = 0
    while count < left:
        frame = (at + count * step) // FRAME
        if (frame >= bound) if step >= 0 else (frame < bound):
            break
        count += 1
    return count


def window(planes, first, end, loop: Loop, reverse, lo, hi):
    """The window of a short loop with a fade, from first - 2 to end + 2, at half scale: the loop with the fade mixed in
    (loop_mix.inc), ahead of it the loop again, behind it the sample's own frames (held into [lo, hi))."""
    length = end - first
    if reverse:
        frames = range(first, first + loop.fade)
        lowest = first + loop.fade - 2  # PEx's first frame; PEy is one above
    else:
        frames = range(end - loop.fade, end)
        lowest = end - loop.fade
    out = []
    for channel in range(2):
        x = planes[channel].astype(np.int64)
        body = x[first:end] >> 1
        for k in frames:
            upper = (k - lowest) % 2
            if reverse:
                step = (lowest + upper - k) // 2
                t = loop.step if upper else signed(2 * loop.step)
            else:
                step = (k - lowest) // 2
                t = loop.step if upper else 0
            a, b = weights(t, signed(2 * loop.step), step)
            other = x[k + length] if reverse else x[k - length]
            body[k - first] = mixed(x[k], a, other, b) >> 1
        if reverse:
            before = body[np.arange(-2, 0) % length]
            after = x[np.clip(np.arange(end, end + 3), lo, hi - 1)] >> 1
        else:
            before = x[np.clip(np.arange(first - 2, first), lo, hi - 1)] >> 1
            after = body[np.arange(3) % length]
        out.append(np.concatenate([before, body, after]))
    return out


def around(table, frames, at, step, count, first, length):
    """`count` reads that go round the loop [first, first + length); `frames` are its window, from first - 2 on."""
    out = np.zeros((count, 2), np.int64)
    for n in range(count):
        frame, fraction = divmod(at, FRAME)
        taps = frame - first + np.arange(6)
        for channel in range(2):
            out[n, channel] = int((table[fraction >> 24] * frames[channel][taps]).sum())
        at += step
        if at // FRAME >= first + length:
            at -= length * FRAME
        if at // FRAME < first:
            at += length * FRAME
    return out


def reads(table, planes, at, step, count, start, end, wrap, loop: Loop, entered):
    """`count` reads (int Q30) of a loop that loop_reads.inc reads; `wrap` is the loop's length, or 0."""
    reverse = step < 0
    first, fade = loop.first, loop.fade
    lo = start if reverse else min(start, first - fade)
    hi = end + fade if reverse else end

    def plain(where, number):
        return straight(table, planes, where, step, number, lo, hi)

    if not wrap:
        return plain(at, count)
    if fade and wrap > SHORT:
        return _long(plain, at, step, count, end, loop, wrap)
    lead = 0
    if not entered:
        lead = count_before(at, step, count, end - 3 if reverse else first + 2)
    out = plain(at, lead)
    at += lead * step
    left = count - lead
    if not left:
        return out
    while at // FRAME < first:
        at += wrap * FRAME
    while at // FRAME >= end:
        at -= wrap * FRAME
    if fade:
        frames = window(planes, first, end, loop, reverse, lo, hi)
    else:
        taps = first + np.mod(np.arange(-2, wrap + 3), wrap)
        frames = [p[taps].astype(np.int64) for p in planes]
    rest = around(table, frames, at, step, left, first, wrap)
    return np.concatenate([out, rest * 2 if fade else rest])


def _long(plain, at, step, count, end, loop: Loop, wrap):
    reverse = step < 0
    first, fade, inv = loop.first, loop.fade, loop.step
    out = np.zeros((count, 2), np.int64)
    back = -wrap * FRAME if reverse else wrap * FRAME  # to the second read
    whole, part = step >> 32, step & 0xFFFFFFFF

    def second(waiting):
        output, number, where = waiting
        if number <= 0:
            return
        other = plain(where - back, 2 * number)
        frame, fraction = divmod(where, FRAME)
        offset = mulhi(fraction >> 1, inv)
        h = 2 * signed(whole * inv + mulhi(part >> 1, inv))
        if reverse:
            t, h = signed((first + fade - frame) * inv - offset), -h
        else:
            t = signed((frame - (end - fade)) * inv + offset)
        for j in range(number):
            a, b = weights(t, signed(h), j)
            for r in range(2):
                for channel in range(2):
                    n = 2 * (output + j) + r
                    out[n, channel] = mixed(
                        out[n, channel], a, other[2 * j + r, channel], b
                    )

    done, waiting = 0, (0, 0, 0)
    while True:
        left = count - done
        ends = count_before(at, step, left, first if reverse else end)
        before = count_before(at, step, left, first + fade if reverse else end - fade)
        out[done : done + ends] = plain(at, ends)
        second(waiting)
        m0, m1 = (done + before + 1) // 2, (done + ends + 1) // 2
        waiting = (m0, m1 - m0, at + (2 * m0 - done) * step)
        done += ends
        at += ends * step
        if done == count:
            second(waiting)
            return out
        at -= back
