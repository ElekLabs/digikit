"""A bit-exact model of sdk/dsp/sample/pcm16_stereo_fine.inc for plain pieces and loops from start: the reads at twice the
rate, the half-band decimator, the rule that picks the direct or the fine way, and the reader's state. It follows the
reader's own steps, so it is a guard against an accidental change of the numbers and no proof that they are right: that is
support/loop_signal.py. Positions are Python integers in 1/2^32 frames.
The coefficients are the ones in the generated includes (tools/patchkit/reader-table.mjs)."""

from __future__ import annotations

import re
from dataclasses import dataclass, field, replace

import numpy as np

from support.paths import REPO_ROOT
from tools.patchkit.dsp_sample_ref import Cursor, stereo_linear_block


def table_words(include: str) -> np.ndarray:
    """The signed words of the .VAR table of a generated include."""
    text = (REPO_ROOT / "sdk/dsp" / include).read_text()
    words = re.findall(r"0x[0-9a-f]{8}", text.split(".VAR", 1)[1])
    return np.array([int(w, 16) for w in words], np.uint32).view(np.int32)


TAPS = 6
# the reader's DK_SAMPLE_FINE_FRAMES_BEHIND and _AHEAD: the window around the cursor
FRAMES_BEHIND, FRAMES_AHEAD = 2, 3
# 256 rows of six weights
TABLE = table_words("sample/sinc6_table.inc").reshape(256, TAPS)
# the 12 side weights and one spare word
SIDES = table_words("filter/halfband_pair_table.inc")

FRAME = 1 << 32
LEAD = 11  # the decimator's delay, in reads
HISTORY = 2 * LEAD
FRESH, DIRECT, WARMED, ON = range(4)


@dataclass
class State:
    mode: int = FRESH
    last_rate: int = 0
    history: np.ndarray = field(
        default_factory=lambda: np.zeros((HISTORY, 2), np.int64)
    )
    # the cursor has been round the loop
    gone: bool = False


def round_the_loop(cursor: Cursor, gone: bool):
    """(gone round for this block, for the next ones) of a loop from start."""
    if not cursor.done & 2:
        return False, gone
    forward = cursor.rate >= 0
    gone = gone and not (
        cursor.index < cursor.start if forward else cursor.index >= cursor.end
    )
    after = cursor.index + ((cursor.fraction + 32 * cursor.rate) >> 16)
    return gone, gone or (after >= cursor.end if forward else after < cursor.start)


def loop_length(cursor: Cursor, last_rate: int) -> int:
    """The loop's length when the reads wrap, else 0."""
    length = cursor.end - cursor.start
    fast = max(abs(cursor.rate) >> 16, abs(last_rate) >> 16)
    return length if cursor.done & 2 and length >= 2 and fast < length else 0


def reads(planes, position, step, count, lo, hi, wrap, gone):
    """`count` 6-point reads of both int16 planes as int Q30, from `position` by `step`; `wrap` is the loop length or 0.
    Behind the loop (below lo forwards, from hi on backwards) the piece is held until the reads have gone round."""
    out = np.zeros((count, 2), np.int64)
    index, fraction = divmod(position, FRAME)
    forward = step >= 0
    for n in range(count):
        weights = TABLE[fraction >> 24]
        # the header: before a note has gone round, a loop under 5 frames holds its far frame
        ahead = wrap if wrap >= 5 else 0
        below = wrap if gone else (0 if forward else ahead)
        above = wrap if gone else (ahead if forward else 0)
        for tap in range(TAPS):
            at = index - 2 + tap
            while at < lo and below:
                at += below
            while at >= hi and above:
                at -= above
            at = min(max(at, lo), hi - 1)
            for channel in range(2):
                out[n, channel] += int(weights[tap]) * int(planes[channel][at])
        carry, fraction = divmod(fraction + step % FRAME, FRAME)
        index += step // FRAME + carry
        # what lies ahead always wraps, what lies behind only once gone round
        if index >= hi and wrap and (gone or forward):
            index -= wrap
            gone = True
        if index < lo and wrap and (gone or not forward):
            index += wrap
            gone = True
    return out


def decimate(frames: np.ndarray) -> np.ndarray:
    """(HISTORY + 64, 2) int Q30 to (2, 32) float32."""
    out = np.zeros((2, 32), np.float32)
    for m in range(32):
        for channel in range(2):
            total = int(frames[2 * m + LEAD, channel]) << 30
            total += sum(
                int(k) * int(frames[2 * m + 2 * j, channel])
                for j, k in enumerate(SIDES[:-1])
            )
            value = max(-(1 << 31), min((1 << 31) - 1, total >> 31))
            out[channel, m] = np.float32(value) / np.float32(1 << 30)
    return out


def advance(cursor: Cursor):
    """The cursor after 32 outputs, as the linear reader moves it, and how many outputs had a frame to read."""
    lo, hi = cursor.start << 16, cursor.end << 16
    position = cursor.index * 65536 + cursor.fraction
    length = hi - lo
    done, count = 0, 32
    if not lo <= position + 32 * cursor.rate < hi:
        for n in range(32):
            position += cursor.rate
            if lo <= position < hi:
                continue
            if cursor.done & 2 and length >= 2 << 16:
                position += -length if position >= hi else length
                if lo <= position < hi:
                    continue
            done, count = 1, n + 1
            break
    else:
        position += 32 * cursor.rate
    index, fraction = divmod(position, 65536)
    return replace(cursor, index=index, fraction=fraction, done=done), count


def _plays(cursor: Cursor) -> bool:
    return not cursor.done & 1 and cursor.start <= cursor.index < cursor.end


def _fades(cursor: Cursor, last_rate: int) -> bool:
    """The block that turns fine is faded from the linear reader when the cursor stays well inside the piece over it."""
    ends = (cursor.index, cursor.index + (cursor.rate >> 11))
    margin = (max(abs(cursor.rate), abs(last_rate)) >> 13) + 8
    return min(ends) - margin >= cursor.start and max(ends) + margin <= cursor.end


def _path(cursor, lead, step, wrap, gone):
    """(position, step, gone) of the reads: `lead` in 1/2^17 frames ahead of the cursor, `step` in 1/2^23 frames. What
    lies ahead of the loop wraps into it, what lies behind only when the cursor has gone round."""
    position = cursor.index * FRAME + (cursor.fraction << 16) + (lead << 15)
    if wrap:
        index, fraction = divmod(position, FRAME)
        forward = cursor.rate >= 0
        while index < cursor.start and (gone or not forward):
            gone = True
            index += wrap
        while index >= cursor.end and (gone or forward):
            gone = True
            index -= wrap
        position = index * FRAME + fraction
    return position, step << 9, gone


def _prime(planes, cursor, rate, wrap, state, gone):
    position, step, gone = _path(cursor, -LEAD * rate, 64 * rate, wrap, gone)
    state.history = reads(
        planes, position, step, HISTORY, cursor.start, cursor.end, wrap, gone
    )


def block(planes, cursor: Cursor, state: State):
    """One call of the reader: (outputs (2, 32), cursor after, state after). `state` is not changed."""
    state = replace(state, history=state.history.copy())
    rate = cursor.rate
    fresh = state.mode == FRESH
    gone, state.gone = round_the_loop(cursor, state.gone)
    exact = abs(rate) == 65536 and cursor.fraction == 0
    if exact and state.mode <= DIRECT:
        out, after = stereo_linear_block(planes, cursor)
        state.mode, state.last_rate = DIRECT, rate
        return out, after, state
    if state.mode == DIRECT:
        out, after = stereo_linear_block(planes, cursor)
        # The loop bit is the caller's: the stored done word has lost it.
        again = replace(after, done=after.done | (cursor.done & 2))
        if _plays(again):
            _prime(planes, again, rate, loop_length(again, rate), state, state.gone)
            state.mode, state.last_rate = WARMED, rate
        return out, after, state
    if not _plays(cursor):
        return np.zeros((2, 32), np.float32), replace(cursor, done=1), state
    if fresh:
        # a note that starts pitched is primed like any other
        state.last_rate = rate
        _prime(planes, cursor, rate, loop_length(cursor, rate), state, gone)
    last = state.last_rate
    wrap = loop_length(cursor, last)
    lead = 64 * rate + LEAD * (rate - last)
    position, step, entered = _path(cursor, LEAD * last, lead, wrap, gone)
    after, count = advance(cursor)
    # a voice that ends in this block needs only the reads under its last outputs
    number = 2 * count if after.done else 64
    fresh_reads = np.zeros((64, 2), np.int64)
    fresh_reads[:number] = reads(
        planes, position, step, number, cursor.start, cursor.end, wrap, entered
    )
    frames = np.concatenate([state.history, fresh_reads])
    out = decimate(frames)
    state.history = frames[64:].copy()
    out[:, count:] = 0
    if state.mode == WARMED and _fades(cursor, last):
        plain, _ = stereo_linear_block(planes, cursor)
        weight = np.arange(1, 33, dtype=np.float32) / np.float32(32)
        out = (out - plain) * weight + plain
    state.mode, state.last_rate = ON, rate
    return out, after, state
