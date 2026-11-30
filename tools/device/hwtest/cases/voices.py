"""voices: core/voice-pool (SETTINGS > DIGIKIT > VOICES, PARA, ANALOG) with MIDI notes: track 1 (XFADE) on channel 1, track 2 (a stock
sample machine with a pitched sample) on channel 2. Pitches are measured against the track's own note 60.

- VOICES 1 is stock: a chord on track 2 sounds only its last note; VOICES 4: every note of the chord at its pitch;
- Nina: track 1 at VOICES 16 holds 16 notes, a note on track 2 takes a voice (it sounds) without a click; every note off ends in silence;
- PARA TIME at VOICES 16: 32 held notes on the stock machine and on XFADE, at least PARA_PRESENT_MIN at their pitches, no clipping;
- velocity: a second (paired) note at velocity 40 against one at 127 plays at about 0.042 of it;
- ANALOG: repeated notes at ANALOG 0 are equal in pitch (stock); at 127 they differ by a few cents; back at 0 equal again.
"""

from __future__ import annotations

import math
from typing import Any

from tools.device.hwtest import audio

ID = "voices"
TIMEOUT_S = 900
CLICK_MAX = 3.0
STUCK_PEAK = 0.002  # the last 0.3 s after every note off
PARA_PRESENT_MIN = 30  # of 32
CLIP = 0.99
VEL_RATIO = (0.015, 0.12)  # 10^((40 - 127) / 63) = 0.042
STOCK_SPREAD_MAX_CENTS = 0.5
ANALOG_SPREAD_MIN_CENTS = 1.5
LOW_HZ = 150.0  # the lowest note of a 32-note stack


def base_pitch(ctx: Any, ch: int) -> float:
    x = ctx.s.note_capture(f"base-ch{ch + 1}", [(ch, 60, 100)], 700)
    f = audio.pitch(audio.seg(x, 0.3, 0.6), 40, 12000)
    ctx.check(
        f == f,
        f"channel {ch + 1}: note 60 does not sound (track {ch + 1} needs a pitched sample)",
    )
    return f


def hz(f0: float, n: int) -> float:
    return f0 * 2 ** ((n - 60) / 12)


def silent_after(ctx: Any, x: Any, what: str) -> None:
    tail = audio.mono(x)[-int(0.3 * audio.RATE) :]
    ctx.check(
        audio.peak(tail) < STUCK_PEAK,
        f"{what}: a note keeps sounding after every note off (peak {audio.peak(tail):.4f})",
    )


def stack(ctx: Any, ch: int, f0: float, name: str) -> dict[str, Any]:
    n_lo = 60 + math.ceil(12 * math.log2(LOW_HZ / f0))
    notes = list(range(n_lo, n_lo + 32))
    x = ctx.s.note_capture(name, [(ch, n, 100) for n in notes], 900, tail_ms=1500)
    y = audio.seg(x, 0.35, 0.75)
    present = audio.tones_present(y, [hz(f0, n) for n in notes], rel_db=-30)
    pk = audio.peak(audio.mono(x))
    silent_after(ctx, x, name)
    return {"present": sum(present), "peak": round(pk, 3)}


def spread(ctx: Any, name: str, f0: float) -> float:
    fs = []
    for i in range(6):
        x = ctx.s.note_capture(f"{name}-{i}", [(1, 60, 100)], 350, tail_ms=150)
        fs.append(audio.pitch(audio.seg(x, 0.06, 0.32), f0 * 0.9, f0 * 1.1))
    c = [audio.cents(f, f0) for f in fs if f == f]
    ctx.check(len(c) == 6, f"{name}: a repeated note did not sound")
    return max(c) - min(c)


def run(ctx: Any) -> None:
    s, dk = ctx.s, ctx.dk
    m = ctx.metrics
    s.reset_pattern(1)
    for t in (1, 2):
        dk.set_voices(t, 1)
        dk.set_para(t, 0)
        dk.set_analog(t, 0)
    f1, f2 = base_pitch(ctx, 0), base_pitch(ctx, 1)
    m["f0"] = [round(f1, 1), round(f2, 1)]
    chord = [60, 64, 67]
    x = s.note_capture("stock-chord", [(1, n, 100) for n in chord], 600)
    got = audio.tones_present(audio.seg(x, 0.25, 0.55), [hz(f2, n) for n in chord])
    m["stock_chord"] = got
    ctx.check(
        got == [False, False, True],
        f"VOICES 1 is not stock: chord tones present {got}, expected only the last",
    )
    dk.set_voices(2, 4)
    x = s.note_capture("voices4-chord", [(1, n, 100) for n in chord], 600, tail_ms=1200)
    got = audio.tones_present(audio.seg(x, 0.25, 0.55), [hz(f2, n) for n in chord])
    m["voices4_chord"] = got
    ctx.check(all(got), f"VOICES 4: chord tones present {got}")
    silent_after(ctx, x, "VOICES 4 chord")
    # Nina: 16 held notes on track 1, then track 2 borrows a voice
    dk.set_voices(1, 16)
    notes = list(range(48, 64))

    def nina() -> None:
        for n in notes:
            s.p.note(0, n, 100)
        s.p.wait(600)
        s.p.note(1, 72, 100)
        s.p.wait(600)
        for n in notes:
            s.p.off(0, n)
        s.p.off(1, 72)

    x = s.capture("nina", nina, 1500)
    y = audio.mono(x)
    borrowed = audio.tones_present(audio.seg(x, 0.75, 1.15), [hz(f2, 72)])[0]
    r = audio.click_ratio(y[int(0.3 * audio.RATE) : int(1.15 * audio.RATE)])
    m["nina"] = {"borrowed_plays": borrowed, "click_ratio": round(r, 2)}
    ctx.check(
        borrowed,
        "VOICES 16: the note of track 2 did not sound while track 1 held 16 notes",
    )
    ctx.check(
        r <= CLICK_MAX,
        f"VOICES 16: a click when track 2 took a voice (step ratio {r:.2f})",
    )
    silent_after(ctx, x, "Nina")
    # PARA 32 notes
    for t, ch, f0, name in ((2, 1, f2, "para32-stock"), (1, 0, f1, "para32-xfade")):
        dk.set_voices(t, 16)
        dk.set_para(t, 1)
        r2 = stack(ctx, ch, f0, name)
        m[name] = r2
        ctx.check(
            r2["present"] >= PARA_PRESENT_MIN,
            f"{name}: {r2['present']} of 32 notes at their pitch",
        )
        ctx.check(r2["peak"] < CLIP, f"{name}: clipping (peak {r2['peak']})")
    # velocity of a paired note
    dk.set_voices(2, 1)
    x = s.note_capture("para-vel", [(1, 60, 127), (1, 67, 40)], 700, tail_ms=1200)
    y = audio.seg(x, 0.3, 0.6)
    ratio = audio.tone_amp(y, hz(f2, 67)) / max(audio.tone_amp(y, hz(f2, 60)), 1e-9)
    m["para_velocity_ratio"] = round(ratio, 4)
    ctx.check(
        VEL_RATIO[0] <= ratio <= VEL_RATIO[1],
        f"PARA: velocity 40 against 127 plays at {ratio:.3f}, expected about 0.042",
    )
    # ANALOG
    dk.set_para(2, 0)
    a0 = spread(ctx, "analog0", f2)
    dk.set_analog(2, 127)
    a127 = spread(ctx, "analog127", f2)
    dk.set_analog(2, 0)
    back = spread(ctx, "analog0-again", f2)
    m["analog_spread_cents"] = [round(a0, 2), round(a127, 2), round(back, 2)]
    ctx.check(
        a0 <= STOCK_SPREAD_MAX_CENTS,
        f"ANALOG 0: repeated notes differ by {a0:.2f} cents (stock: equal)",
    )
    ctx.check(
        a127 >= ANALOG_SPREAD_MIN_CENTS,
        f"ANALOG 127: repeated notes differ by only {a127:.2f} cents",
    )
    ctx.check(
        back <= STOCK_SPREAD_MAX_CENTS,
        f"ANALOG back to 0: repeated notes differ by {back:.2f} cents",
    )
