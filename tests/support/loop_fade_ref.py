"""Numerical model of a loop's fade over the fine reader (support/fine_reader_ref.py): a whole note from START, forwards or
backwards, loop [first, end). The fade is read twice and mixed with one weight a read, ahead of one half-band.

forward   the fade is the last `fade` frames of the loop; the second read is one loop length back.
backward  the fade is the first `fade` frames of the loop; the second read is one loop length on.
The first read sees real frames on the far side of the point where it lands after a wrap (below `first` forwards, above `end`
backwards), so that it goes on from the second read without a step."""

from __future__ import annotations

import numpy as np

from support import fine_reader_ref as ref

ONE = 65536
# how far a curve bends from equal gain: the weights at the middle of the fade are 0.5 + bend / 4
BENDS = {"equal gain": 0.0, "middle": 0.4, "equal power": 0.828}
# the product's curve; the others are kept to compare
BEND = BENDS["equal power"]


def weights(t, bend):
    """(weight that goes out, weight that comes in) at t = 0 .. 1 of the fade."""
    middle = bend * t * (1 - t)
    return 1 - t + middle, t + middle


def path(start, first, end, rate, count, reverse):
    """The positions (in frames, float) of `count` steps from the first frame of the note, wrapped into the loop."""
    length = end - first
    if reverse:
        at = end - 1 - rate * np.arange(count)
        return np.where(at >= first, at, first + np.mod(at - first, length))
    at = start + rate * np.arange(count)
    return np.where(at < end, at, first + np.mod(at - first, length))


def six_point(x, at, held_lo, held_hi, loop=None):
    """6-point reads of x at `at`. A tap past the loop wraps into it (`loop` = (from, to, length)), else it is held."""
    index = np.floor(at).astype(np.int64)
    rows = ref.TABLE[((at - index) * 256).astype(np.int64)].astype(np.int64)
    taps = index[:, None] + np.arange(-2, 4)
    if loop:
        below, above, length = loop
        if above is not None:
            taps = np.where(taps >= above, taps - length, taps)
        if below is not None:
            taps = np.where(taps < below, taps + length, taps)
    taps = np.clip(taps, held_lo, held_hi - 1)
    return (rows * x[taps]).sum(axis=1)


def place_weight(at, first, end, fade, reverse):
    """t of each position: 0 outside the fade, 1 where the loop turns."""
    if not fade:
        return np.zeros(len(at))
    t = (first + fade - at) / fade if reverse else (at - (end - fade)) / fade
    return np.clip(t, 0, 1)


def faded_reads(x, start, first, end, fade, rate, count, reverse, bend):
    """The reader's reads (int Q30) of a note of `count` steps of `rate` frames."""
    x = x.astype(np.int64)
    length = end - first
    at = path(start, first, end, rate, count, reverse)
    if reverse:
        high = min(len(x), end + 3) if fade else end
        main = six_point(x, at, first, high, (first, None, length))
        other = six_point(x, at + length, first, min(len(x), end + fade))
    else:
        low = min(start, max(0, first - 2)) if fade else start
        main = six_point(x, at, low, end + 3 if fade else end, (None, end, length))
        other = six_point(x, at - length, max(0, first - fade - 2), end)
    t = place_weight(at, first, end, fade, reverse)
    a, b = weights(t, bend)
    mixed = np.rint(main * a + other * b).astype(np.int64)
    return np.where(t > 0, mixed, main)


def play(x, start, first, end, fade, rate, outputs, reverse=False, bend=BEND):
    """A note: int16 source to float outputs in int16 units. At the original pitch the frames are exact outside the fade."""
    if rate == 1:
        at = path(start, first, end, 1, outputs, reverse).astype(np.int64)
        other = np.clip(at + (end - first) * (1 if reverse else -1), 0, len(x) - 1)
        t = place_weight(at, first, end, fade, reverse)
        a, b = weights(t, bend)
        return np.where(t > 0, x[at] * a + x[other] * b, x[at])
    # the decimator's output is 11 reads behind its first input, so the reads run that far ahead
    reads = faded_reads(
        x, start, first, end, fade, rate / 2, 2 * outputs + ref.HISTORY, reverse, bend
    )
    reads = np.concatenate([np.full(ref.LEAD, reads[0]), reads])
    total = reads[ref.LEAD : ref.LEAD + 2 * outputs : 2] << 30
    for j, k in enumerate(ref.SIDES[:-1]):
        total = total + int(k) * reads[2 * j : 2 * j + 2 * outputs : 2]
    return (total >> 31) / ONE * 2
