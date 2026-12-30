"""Numerical reference for sdk/dsp/sample/float.inc; no storage or resource policy."""

from collections.abc import Mapping, Sequence
from dataclasses import dataclass, replace

import numpy as np


@dataclass
class Cursor:
    """Six integer state words; signed rate is Q16.16, fraction is unsigned16."""

    start: int
    end: int
    index: int
    fraction: int
    rate: int
    done: int = 0


def cursor_step(index: int, fraction: int, rate: int) -> tuple[int, int]:
    """Exact split update, with no conversion of absolute position to float."""
    total = fraction + (rate & 65535)
    return index + (rate >> 16) + (total >> 16), total & 65535


def linear_block(
    source: Sequence[float] | Mapping[int, float], state: Cursor
) -> tuple[np.ndarray, Cursor]:
    """Read 32 samples; return output and copied state, preserving authoritative done."""
    st = replace(state)
    out = np.zeros(32, dtype=np.float32)
    for n in range(32):
        if not st.start <= st.index < st.end:
            st.done = 1
        if st.done:
            break
        a = np.float32(source[st.index])
        b = np.float32(source[min(st.index + 1, st.end - 1)])
        f = np.float32(st.fraction / 65536)
        out[n] = a + f * (b - a)
        st.index, st.fraction = cursor_step(st.index, st.fraction, st.rate)
        if not st.start <= st.index < st.end:
            st.done = 1
    return out, st


def stereo_linear_block(channels: Sequence, state: Cursor) -> tuple[np.ndarray, Cursor]:
    """sdk/dsp/sample/pcm16_stereo.inc over two int16 planes, with the loop option (bit 1 of done): one arbitrary-precision
    position drives both planes; the position wraps once per crossing."""
    st = replace(state)
    loop = bool(st.done & 2)
    st.done &= 1
    length = st.end - st.start
    position = st.index * 65536 + st.fraction
    out = np.zeros((2, 32), dtype=np.float32)
    for n in range(32):
        index, fraction = divmod(position, 65536)
        if not st.start <= index < st.end:
            st.done = 1
        if st.done:
            break
        nxt = min(index + 1, st.end - 1)
        if loop and st.rate >= 0 and index + 1 >= st.end:
            nxt = st.start
        for channel, source in enumerate(channels):
            a = np.float32(source[index] / 32768)
            b = np.float32(source[nxt] / 32768)
            difference = np.float32(b - a)
            product = np.float32(np.float32(fraction / 65536) * difference)
            out[channel, n] = np.float32(a + product)
        position += st.rate
        if not st.start * 65536 <= position < st.end * 65536:
            if loop and length >= 2:
                position += (
                    -length * 65536 if position >= st.end * 65536 else length * 65536
                )
                if st.start * 65536 <= position < st.end * 65536:
                    continue
            st.done = 1
    st.index, st.fraction = divmod(position, 65536)
    return out, st
