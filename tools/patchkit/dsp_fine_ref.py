"""Numerical reference for sdk/dsp/sample/pcm16_stereo_fine.inc: the in-range block of one plane, no bounds or loop."""

from __future__ import annotations

import numpy as np

from tools.patchkit import dsp_ref, reader_table

FRACTION = 1 << 32  # one frame, in the units of the position below


def reads(source: np.ndarray, position: int, step: int, count: int) -> np.ndarray:
    """`count` 6-point reads of int16 frames as float32, from `position` by `step` (both in 1/2^32 frames)."""
    at = position + step * np.arange(count, dtype=np.int64)
    index, phase = at >> 32, (at >> 24) & 255
    window = np.asarray(source, dtype=np.int64)[index[:, None] + np.arange(-2, 4)]
    sums = np.sum(window * reader_table.rows()[phase], axis=1)
    return (sums.astype(np.float32) / np.float32(1 << 30)).astype(np.float32)


def fine_block(source, index: int, fraction: int, rate: int, ring: np.ndarray):
    """32 outputs of one plane; returns (out, index, fraction, ring). `rate` is Q16.16 frames per output."""
    position = (index << 32) + (fraction << 16)
    out, ring, _ = dsp_ref.halfband_down(
        reads(source, position, rate << 15, 64), ring, 0
    )
    end = (position + (rate << 21)) >> 16
    return out, end >> 16, end & 0xFFFF, ring
