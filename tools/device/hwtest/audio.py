"""Measurements on captured audio (48 kHz float, frames x channels): level, pitch, tone amplitude, the sample-step click metric, note onsets.

The same code reads the device's USB audio and the emulator's PCM tap, so a threshold means the same on both.
"""

from __future__ import annotations

import math
import struct
from pathlib import Path
from typing import Any

import numpy as np

from tools.emulator import audiocheck

RATE = 48000
Array = Any  # numpy arrays (numpy's own types are not in the checked files)


def load(path: Path) -> Array:
    """Frames x 2 float32 at 48 kHz (a mono file is doubled)."""
    rate, x = audiocheck.load(path)
    if rate != RATE:
        raise ValueError(f"{path}: {rate} Hz, expected {RATE}")
    x = np.asarray(x, dtype=np.float32)
    return np.stack([x, x], axis=1) if x.ndim == 1 else x[:, :2]


def save(path: Path, x: Array) -> None:
    """Frames x channels as a 32-bit float WAV."""
    a = np.asarray(x, dtype="<f4")
    a = a.reshape(len(a), -1)
    ch = a.shape[1]
    data = a.tobytes()
    fmt = struct.pack("<IHHIIHH", 16, 3, ch, RATE, RATE * ch * 4, ch * 4, 32)
    path.write_bytes(
        b"RIFF"
        + struct.pack("<I", 36 + len(data))
        + b"WAVEfmt "
        + fmt
        + b"data"
        + struct.pack("<I", len(data))
        + data
    )


def tone_wav(path: Path, head_s: float = 0.25, seconds: float = 3.0) -> None:
    """The suite's test sample: `head_s` of 440 Hz, then 220 Hz to the end (a whole number of cycles of both), PCM16 mono, amplitude 0.43.
    The head tells a note that starts from its first frame; the body is a steady tone for pitch, level and click checks."""
    n = int(seconds * RATE)
    t = np.arange(n) / RATE
    head = int(head_s * RATE)
    x = np.where(
        np.arange(n) < head, np.sin(2 * np.pi * 440 * t), np.sin(2 * np.pi * 220 * t)
    )
    pcm = np.round(14000 * x).astype("<i2").tobytes()
    fmt = struct.pack("<IHHIIHH", 16, 1, 1, RATE, RATE * 2, 2, 16)
    path.write_bytes(
        b"RIFF"
        + struct.pack("<I", 36 + len(pcm))
        + b"WAVEfmt "
        + fmt
        + b"data"
        + struct.pack("<I", len(pcm))
        + pcm
    )


def mono(x: Array) -> Array:
    return x.mean(axis=1) if x.ndim == 2 else x


def seg(x: Array, a_s: float, b_s: float) -> Array:
    return mono(x)[max(0, int(a_s * RATE)) : max(0, int(b_s * RATE))]


def peak(y: Array) -> float:
    return float(np.max(np.abs(y))) if len(y) else 0.0


def rms(y: Array) -> float:
    return float(np.sqrt(np.mean(np.square(y, dtype=np.float64)))) if len(y) else 0.0


def db(v: float) -> float:
    return 20 * math.log10(max(v, 1e-9))


def onset(y: Array, threshold: float = 0.003, start: int = 0) -> int | None:
    """The first frame at or after START whose magnitude passes THRESHOLD."""
    hit = np.flatnonzero(np.abs(y[start:]) > threshold)
    return int(hit[0]) + start if len(hit) else None


def tone_amp(y: Array, hz: float) -> float:
    """The amplitude of the HZ component of y (a Hann-windowed DFT bin)."""
    if len(y) < 16:
        return 0.0
    n = np.arange(len(y))
    w = 0.5 - 0.5 * np.cos(2 * np.pi * n / len(y))
    ph = 2 * np.pi * hz * n / RATE
    re, im = float(np.sum(w * y * np.cos(ph))), float(np.sum(w * y * np.sin(ph)))
    return 2 * math.hypot(re, im) / float(np.sum(w))


def spectrum(y: Array, pad: int = 4) -> tuple[Array, Array]:
    """(frequencies, magnitudes) of a Hann-windowed, zero-padded FFT."""
    n = len(y) * pad
    mag = np.abs(np.fft.rfft(y * np.hanning(len(y)), n))
    return np.fft.rfftfreq(n, 1 / RATE), mag


def pitch(y: Array, fmin: float = 40.0, fmax: float = 12000.0) -> float:
    """The frequency of the strongest spectral peak between FMIN and FMAX (parabolic interpolation); NaN for silence."""
    if len(y) < 256 or peak(y) < 1e-4:
        return math.nan
    f, m = spectrum(y)
    band = (f >= fmin) & (f <= fmax)
    idx = np.flatnonzero(band)
    k = int(idx[np.argmax(m[idx])])
    if 0 < k < len(m) - 1:
        a, b, c = (
            np.log(m[k - 1] + 1e-12),
            np.log(m[k] + 1e-12),
            np.log(m[k + 1] + 1e-12),
        )
        d = 0.5 * (a - c) / (a - 2 * b + c) if (a - 2 * b + c) != 0 else 0.0
        return float(f[k] + d * (f[1] - f[0]))
    return float(f[k])


def cents(a: float, b: float) -> float:
    return 1200 * math.log2(a / b) if a > 0 and b > 0 else math.nan


def tones_present(
    y: Array, freqs: list[float], rel_db: float = -30.0, tol: float = 0.015
) -> list[bool]:
    """For each expected frequency: is there a spectral peak within TOL (relative) no more than REL_DB below the strongest one?"""
    f, m = spectrum(y)
    top = float(m.max()) if len(m) else 0.0
    out = []
    for hz in freqs:
        band = (f >= hz * (1 - tol)) & (f <= hz * (1 + tol))
        out.append(
            bool(band.any()) and db(float(m[band].max()) / max(top, 1e-12)) >= rel_db
        )
    return out


def step_windows(y: Array, win: int = 480) -> Array:
    """The largest step between neighbouring samples in each window of WIN frames (10 ms)."""
    d = np.abs(np.diff(y))
    n = len(d) // win
    return d[: n * win].reshape(n, win).max(axis=1) if n else np.zeros(0)


def click_ratio(y: Array, win: int = 480) -> float:
    """The worst window's largest sample step over the median window's: about 1 for a steady tone, well above for a click."""
    w = step_windows(y, win)
    if len(w) < 4:
        return math.nan
    med = float(np.median(w))
    return float(w.max()) / med if med > 0 else math.inf


def band_onsets(
    y: Array, hz: float, frame: int = 240, rise: float = 0.5
) -> list[float]:
    """Times (s) where the HZ component's frame amplitude rises past RISE of its overall maximum (a note head starting)."""
    n = len(y) // frame
    if n < 3:
        return []
    k = np.arange(frame)
    w = np.hanning(frame)
    ph = 2 * np.pi * hz * k / RATE
    c, s = w * np.cos(ph), w * np.sin(ph)
    fr = y[: n * frame].reshape(n, frame)
    a = np.hypot(fr @ c, fr @ s)
    top = float(a.max())
    if top <= 1e-5:
        return []
    on = a > rise * top
    return [i * frame / RATE for i in range(1, n) if on[i] and not on[i - 1]]
