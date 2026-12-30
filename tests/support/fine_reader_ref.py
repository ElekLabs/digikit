"""Numerical reference for sdk/dsp/sample/pcm16_stereo_fine.inc: the reads at twice the rate, the half-band decimator, the
rule that picks the direct or the fine way, and the reader's state. A loop with its own first frame or a fade is in
support/loop_reads_ref.py. Positions are Python integers in 1/2^32 frames.
The coefficients are the ones in the generated includes (tools/patchkit/reader-table.mjs)."""

from __future__ import annotations

import re
from dataclasses import dataclass, field, replace

import numpy as np

from support import loop_reads_ref as looped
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
    held: looped.Loop = looped.Loop()
    # the cursor has been round the loop
    gone: bool = False


@dataclass(frozen=True)
class Play:
    """What a block plays: the loop's first frame, the loop and fade, whether loop_reads.inc reads it, and whether the
    cursor has been round the loop and is in it."""

    first: int
    loop: looped.Loop
    own: bool
    gone: bool


def round_the_loop(cursor: Cursor, first: int, gone: bool):
    """(gone round for this block, the state's word for the next): _dk_fine_round."""
    if not cursor.done & 2:
        return False, gone
    forward = cursor.rate >= 0
    gone = gone and not (
        cursor.index < first if forward else cursor.index >= cursor.end
    )
    after = cursor.index + ((cursor.fraction + 32 * cursor.rate) >> 16)
    return gone, gone or (after >= cursor.end if forward else after < first)


def loop_length(cursor: Cursor, last_rate: int, first: int) -> int:
    """The loop's length when the reads wrap, else 0."""
    length = cursor.end - first
    fast = max(abs(cursor.rate) >> 16, abs(last_rate) >> 16)
    return length if cursor.done & 2 and length >= 2 and fast < length else 0


def reads(planes, position, step, count, lo, hi, wrap):
    """`count` 6-point reads of both int16 planes as int Q30, from `position` by `step`; `wrap` is the loop length or 0."""
    out = np.zeros((count, 2), np.int64)
    index, fraction = divmod(position, FRAME)
    after_end = lo if wrap else hi - 1
    for n in range(count):
        weights = TABLE[fraction >> 24]
        frame = index - 2
        if frame < lo:
            frame += wrap
        for tap in range(TAPS):
            if frame >= hi:
                frame = after_end
            at = max(frame, lo)
            frame += 1
            for channel in range(2):
                out[n, channel] += int(weights[tap]) * int(planes[channel][at])
        carry, fraction = divmod(fraction + step % FRAME, FRAME)
        index += step // FRAME + carry
        if index >= hi:
            index -= wrap
        if index < lo:
            index += wrap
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


def advance(cursor: Cursor, first: int | None = None):
    """The cursor after 32 outputs, as the linear reader moves it, and how many outputs had a frame to read."""
    first = cursor.start if first is None else first
    back = cursor.done & 2 and cursor.rate < 0
    lo, hi = (first if back else cursor.start) << 16, cursor.end << 16
    position = cursor.index * 65536 + cursor.fraction
    length = (cursor.end - first) << 16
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


def _path(cursor, lead, step, wrap, play):
    """(position, step, entered) of the reads: `lead` in 1/2^17 frames ahead of the cursor, `step` in 1/2^23 frames. What
    lies ahead of the loop wraps into it, what lies behind only when the cursor has gone round. `entered`: it has, or the
    run starts round the loop."""
    position = cursor.index * FRAME + (cursor.fraction << 16) + (lead << 15)
    entered = play.gone
    if wrap:
        index, fraction = divmod(position, FRAME)
        forward = cursor.rate >= 0
        while index < play.first and (play.gone or not forward):
            entered = entered or not forward
            index += wrap
        while index >= cursor.end and (play.gone or forward):
            entered = entered or forward
            index -= wrap
        position = index * FRAME + fraction
    return position, step << 9, entered


def _reads(planes, position, step, entered, count, cursor, wrap, play):
    start = cursor.start
    frame = position // FRAME
    behind = frame < start + 2 if step >= 0 else frame >= cursor.end - 3
    if not play.own and (entered or not wrap or not behind):
        return reads(planes, position, step, count, start, cursor.end, wrap)
    return looped.reads(
        TABLE,
        planes,
        position,
        step,
        count,
        start,
        cursor.end,
        wrap,
        play.loop,
        entered,
    )


def _prime(planes, cursor, rate, wrap, state, play):
    path = _path(cursor, -LEAD * rate, 64 * rate, wrap, play)
    state.history = _reads(planes, *path, HISTORY, cursor, wrap, play)


def direct(planes, cursor: Cursor, play: Play):
    """A block at the original pitch: (outputs, cursor after)."""
    if not play.own:
        return stereo_linear_block(planes, cursor)
    out = np.zeros((2, 32), np.float32)
    if not _plays(cursor):
        return out, replace(cursor, done=1)
    after, count = advance(cursor, play.first)
    wrap = loop_length(cursor, cursor.rate, play.first)
    path = _path(cursor, 0, cursor.rate << 7, wrap, play)
    got = _reads(planes, *path, count + (count & 1), cursor, wrap, play)
    out[:, :count] = (got[:count].T.astype(np.float32)) / np.float32(1 << 30)
    return out, after


def block(planes, cursor: Cursor, state: State, loop=(0, 0)):
    """One call of the reader: (outputs (2, 32), cursor after, state after). `state` is not changed. `loop` = what the caller
    asks for: the loop's first frame and the length of the fade."""
    state = replace(state, history=state.history.copy())
    rate = cursor.rate
    fresh = state.mode == FRESH
    first, state.held, now = looped.take(cursor, *loop, state.held, fresh)
    own = first != cursor.start or bool(now.fade)
    gone, state.gone = round_the_loop(cursor, first, state.gone)
    play = Play(first, replace(now, first=first), own, gone)
    exact = abs(rate) == 65536 and cursor.fraction == 0
    if exact and state.mode <= DIRECT:
        out, after = direct(planes, cursor, play)
        state.mode, state.last_rate = DIRECT, rate
        return out, after, state
    if state.mode == DIRECT:
        out, after = direct(planes, cursor, play)
        # The loop bit is the caller's: the stored done word has lost it.
        again = replace(after, done=after.done | (cursor.done & 2))
        if _plays(again):
            play = replace(play, gone=state.gone)
            _prime(planes, again, rate, loop_length(again, rate, first), state, play)
            state.mode, state.last_rate = WARMED, rate
        return out, after, state
    if not _plays(cursor):
        return np.zeros((2, 32), np.float32), replace(cursor, done=1), state
    if fresh:
        # a note that starts pitched is primed like any other
        state.last_rate = rate
        _prime(planes, cursor, rate, loop_length(cursor, rate, first), state, play)
    last = state.last_rate
    wrap = loop_length(cursor, last, first)
    lead = 64 * rate + LEAD * (rate - last)
    path = _path(cursor, LEAD * last, lead, wrap, play)
    after, count = advance(cursor, first)
    # a voice that ends in this block needs only the reads under its last outputs
    number = 2 * count if after.done else 64
    fresh_reads = np.zeros((64, 2), np.int64)
    fresh_reads[:number] = _reads(planes, *path, number, cursor, wrap, play)
    frames = np.concatenate([state.history, fresh_reads])
    out = decimate(frames)
    state.history = frames[64:].copy()
    out[:, count:] = 0
    if state.mode == WARMED and _fades(cursor, last):
        plain, _ = direct(planes, cursor, play)
        weight = np.arange(1, 33, dtype=np.float32) / np.float32(32)
        out = (out - plain) * weight + plain
    state.mode, state.last_rate = ON, rate
    return out, after, state
