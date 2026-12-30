"""The judge of a note of the fine reader (sdk/dsp/sample/pcm16_stereo_fine.inc), from the definition alone: the note's
signal unrolled in the order it is heard, as one straight line, read at the exact place of each output. It has no blocks,
modes or wrapped positions, so it can not share them with the reader. Only the filters' coefficients are the reader's."""

from __future__ import annotations

import numpy as np

from support.fine_reader_ref import LEAD, SIDES, TABLE

# held frames before the first of a note, more than the reads ever look back
PAD = 512
# the equal power curve: out = 1 - t + b t (1 - t), in = t + b t (1 - t)
BEND = 4 * (np.sqrt(0.5) - 0.5)


def unrolled(x, start, first, end, fade, reverse, frames):
    """The signal at each distance -PAD .. frames - 1 from the note's first frame (start, backwards end - 1): [start, end),
    then the loop [first, end) again and again, each pass with its last `fade` frames (backwards its first) crossfaded at
    equal power into the frames one loop length before (after) them. Behind the first frame it is held, but with a fade it
    is the sample's own frames."""
    x = np.asarray(x, np.float64)
    length = end - first
    way = -1 if reverse else 1
    at = (end - 1 if reverse else start) + way * np.arange(frames)
    outside = at < first if reverse else at >= end
    at = np.where(outside, first + np.mod(at - first, length), at)
    out = x[at]
    if fade:
        t = (first + fade - at if reverse else at - (end - fade)) / fade
        t = np.clip(t, 0, 1)
        other = x[np.clip(at - way * length, 0, len(x) - 1)]
        middle = BEND * t * (1 - t)
        out = np.where(t > 0, out * (1 - t + middle) + other * (t + middle), out)
    before = np.full(PAD, out[0])
    if fade:
        behind = (end - 1 if reverse else start) - way * np.arange(PAD, 0, -1)
        low, high = (start, end + fade) if reverse else (min(start, first - fade), end)
        before = x[np.clip(behind, low, high - 1)]
    return np.concatenate([before, out])


def heard(x, start, first, end, fade, reverse, rates, done=0.0):
    """The 32 outputs of each block in int16 steps; `rates`: the frames an output moves, block by block; `done`: how far
    along the signal the note begins. The reads lie on one line, half an output's way apart and 11 reads ahead of the
    cursor; a block whose rate differs takes the change of that lead along (the reader's header, TIME). An output is the
    half-band of the reads round it. Until a note has left its own pitch an output is its frame."""
    rates = np.abs(np.asarray(rates, np.float64))
    cursor = done + 32 * np.concatenate([[0], np.cumsum(rates)[:-1]])
    begin = cursor + LEAD * np.concatenate([rates[:1], rates[:-1]]) / 2
    finish = cursor + 32 * rates + LEAD * rates / 2
    history = done + (np.arange(2 * LEAD) - LEAD) * rates[0] / 2
    at = np.concatenate(
        [history]
        + [a + np.arange(64) * (b - a) / 64 for a, b in zip(begin, finish, strict=True)]
    )
    frames = cursor.repeat(32) + np.tile(np.arange(32), len(rates))
    length = int(max(at.max(), frames.max())) + 8
    line = unrolled(x, start, first, end, fade, reverse, length)
    origin, way = PAD, 1
    if reverse:
        # the reader's six taps are not symmetric: read backwards material in the order of its frames
        line, origin, way = line[::-1], len(line) - 1 - PAD, -1
    places = origin + way * at
    index = np.floor(places).astype(np.int64)
    rows = TABLE[((places - index) * 256).astype(np.int64)].astype(np.float64)
    reads = (rows * line[index[:, None] + np.arange(-2, 4)]).sum(axis=-1) / 2**15
    taps = 2 * np.arange(32 * len(rates))[:, None] + 2 * np.arange(len(SIDES) - 1)
    sides = SIDES[:-1].astype(np.float64)
    centres = reads[taps[:, 0] + LEAD]
    out = (centres * 2**30 + (reads[taps] * sides).sum(axis=1)) / 2**31
    own_pitch = np.repeat(np.cumprod(rates == 1) * (cursor % 1 == 0), 32).astype(bool)
    straight = line[(origin + way * np.floor(frames)).astype(np.int64)]
    return np.where(own_pitch, straight, out)
