"""voices: core/voice-pool (SETTINGS > DIGIKIT > VOICES, PARA, ANALOG) with MIDI notes: track 1 (XFADE) on channel 1, track 2 (a stock
sample machine with a pitched sample) on channel 2. Pitches are measured against the track's own note 60.

- the DIGIKIT pages, the PARA pop-up and the ANALOG VOICES list open whole and without a fault (screen-*.png in the run folder);
- VOICES 1 is stock: a chord on track 2 sounds only its last note; VOICES 4 (reserved; tracks 16 to 14 DYN): every note of the chord at its pitch;
- reserved: track 2 at 1 and track 1 DYN with every other track DYN: 16 notes on track 1 leave track 2's voice alone (its note sounds);
- Nina: every track DYN, track 1 holds 16 notes, a note on track 2 takes the oldest voice (it sounds) without a click; every note off ends in silence;
- PARA TIME at VOICES 16 (the other tracks DYN): 32 held notes on the stock machine and on XFADE, at least PARA_PRESENT_MIN at their pitches, no clipping;
- velocity: a second (paired) note at velocity 40 against one at 127 plays at about 0.042 of it;
- ANALOG: repeated notes at ANALOG 0 are equal in pitch (stock); at 127 they differ by about 29 cents (6 voices), at 36 by about 8; back at 0 equal again.
"""

from __future__ import annotations

from typing import Any

from tools.device.hwtest import audio
from tools.device.hwtest.digikit import DYN

ID = "voices"
TIMEOUT_S = 900
CLICK_MAX = 1.5  # the largest sample step around the steal over the steady chord's
MONO_DB = 12  # VOICES 1: the earlier notes of a chord at least this far below the last (a cut voice leaves a short tail)
STUCK_PEAK = 0.006  # the last 0.3 s after every note off
TAIL_MS = 3300  # after the note offs: a one-shot sample (3 s) ends by then, a stuck note does not
PARA_PRESENT_MIN = 30  # of 32
CLIP = 0.99
VEL_RATIO = (0.015, 0.12)  # 10^((40 - 127) / 63) = 0.042
STOCK_SPREAD_MAX_CENTS = 0.5
# 6 RR voices: the profiles spread 8.2 cents at ANALOG 36 (127 before the 3.5x scale), 28.7 at 127 (each plus the drift)
ANALOG_SPREAD_MIN_CENTS = 20.0
ANALOG36_SPREAD_CENTS = (5.0, 12.0)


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
    n_lo = (
        60  # notes at or above the sample's own pitch: a one-shot ends within TAIL_MS
    )
    notes = list(range(n_lo, n_lo + 32))
    x = ctx.s.note_capture(name, [(ch, n, 100) for n in notes], 900, tail_ms=TAIL_MS)
    y = audio.seg(x, 0.03, 0.16)  # early: the highest notes of a short sample end soon
    body = audio.tones_present(y, [hz(f0, n) for n in notes], rel_db=-30)
    head = audio.tones_present(
        y, [2 * hz(f0, n) for n in notes], rel_db=-30
    )  # the test sample starts an octave up (its 440 Hz head)
    present = [a or b for a, b in zip(body, head, strict=True)]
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
    dk.reserve({1: 1, 2: 1})
    for t in (1, 2):
        dk.set_para(t, 0)
        dk.set_analog(t, 0)
    dk.tour()  # every DIGIKIT page and pop-up opens whole, without a fault
    f1, f2 = base_pitch(ctx, 0), base_pitch(ctx, 1)
    m["f0"] = [round(f1, 1), round(f2, 1)]
    fails: list[str] = []

    def chk(
        ok: bool, why: str
    ) -> None:  # every part runs; the failures are reported together
        if not ok:
            fails.append(why)

    chord = [60, 64, 67]
    x = s.note_capture("stock-chord", [(1, n, 100) for n in chord], 600)
    y = audio.seg(x, 0.25, 0.55)
    amps = [audio.tone_amp(y, hz(f2, n)) for n in chord]
    rel = [round(audio.db(a / max(amps[-1], 1e-9)), 1) for a in amps]
    m["stock_chord_db"] = rel
    chk(
        all(r <= -MONO_DB for r in rel[:-1]),
        f"VOICES 1 is not stock: the chord's earlier notes at {rel[:-1]} dB of the last (mono: below -{MONO_DB})",
    )
    dk.reserve({2: 4})
    x = s.note_capture(
        "voices4-chord", [(1, n, 100) for n in chord], 600, tail_ms=TAIL_MS
    )
    got = audio.tones_present(audio.seg(x, 0.25, 0.55), [hz(f2, n) for n in chord])
    m["voices4_chord"] = got
    chk(all(got), f"VOICES 4: chord tones present {got}")
    silent_after(ctx, x, "VOICES 4 chord")
    # reserved: track 2 keeps its voice under 16 notes of track 1 (DYN, every other track DYN: 15 voices)
    dk.reserve({2: 1, **{t: DYN for t in range(1, 17) if t != 2}})
    notes = list(range(60, 76))
    x = s.note_capture(
        "reserved", [(0, n, 100) for n in notes] + [(1, 72, 100)], 600, tail_ms=TAIL_MS
    )
    kept = audio.tones_present(audio.seg(x, 0.3, 0.55), [hz(f2, 72)])[0]
    m["reserved_plays"] = kept
    chk(
        kept,
        "VOICES 1 reserved: track 2's note did not sound under 16 notes of track 1",
    )
    silent_after(ctx, x, "reserved")
    # Nina: every track DYN, 16 held notes on track 1, then track 2 takes the oldest voice
    dk.set_voices(2, DYN)

    steal: list[float] = []

    def nina() -> None:
        for n in notes:
            s.p.note(0, n, 100)
        s.p.wait(600)
        steal.append(s.at())
        s.p.note(1, 72, 100)
        s.p.wait(600)
        for n in notes:
            s.p.off(0, n)
        s.p.off(1, 72)

    x = s.capture("nina", nina, TAIL_MS)
    y = audio.mono(x)
    borrowed = audio.tones_present(audio.seg(x, 0.75, 1.15), [hz(f2, 72)])[0]
    steal_at = int(steal[0] * audio.RATE)  # track 2's note on
    win = int(0.05 * audio.RATE)
    around = audio.step_windows(y[steal_at - win : steal_at + win]).max(initial=0.0)
    steady = audio.step_windows(y[int(0.85 * audio.RATE) : int(1.15 * audio.RATE)]).max(
        initial=1e-9
    )
    r = float(
        around / steady
    )  # the steal's largest sample step against the steady chord's (with the new note)
    m["nina"] = {"borrowed_plays": borrowed, "click_ratio": round(r, 2)}
    chk(
        borrowed,
        "DYN: the note of track 2 did not sound while track 1 held 16 notes",
    )
    chk(
        r <= CLICK_MAX,
        f"DYN: a click when track 2 took a voice (step ratio {r:.2f})",
    )
    silent_after(ctx, x, "Nina")
    # PARA 32 notes
    for t, ch, f0, name in ((2, 1, f2, "para32-stock"), (1, 0, f1, "para32-xfade")):
        dk.reserve({t: 16})
        dk.set_para(t, 1)
        r2 = stack(ctx, ch, f0, name)
        m[name] = r2
        chk(
            r2["present"] >= PARA_PRESENT_MIN,
            f"{name}: {r2['present']} of 32 notes at their pitch",
        )
        chk(r2["peak"] < CLIP, f"{name}: clipping (peak {r2['peak']})")
    # velocity of a paired note
    dk.reserve({1: DYN, 2: 1})
    x = s.note_capture("para-vel", [(1, 60, 127), (1, 67, 40)], 700, tail_ms=TAIL_MS)
    y = audio.seg(x, 0.3, 0.6)
    ratio = audio.tone_amp(y, hz(f2, 67)) / max(audio.tone_amp(y, hz(f2, 60)), 1e-9)
    m["para_velocity_ratio"] = round(ratio, 4)
    chk(
        VEL_RATIO[0] <= ratio <= VEL_RATIO[1],
        f"PARA: velocity 40 against 127 plays at {ratio:.3f}, expected about 0.042",
    )
    # ANALOG
    dk.set_para(2, 0)
    a0 = spread(ctx, "analog0", f2)
    dk.set_analog(2, 127)
    a127 = spread(ctx, "analog127", f2)
    dk.set_analog(2, 36)
    a36 = spread(ctx, "analog36", f2)
    dk.set_analog(2, 0)
    back = spread(ctx, "analog0-again", f2)
    m["analog_spread_cents"] = [round(a0, 2), round(a127, 2), round(back, 2)]
    m["analog36_spread_cents"] = round(a36, 2)
    chk(
        a0 <= STOCK_SPREAD_MAX_CENTS,
        f"ANALOG 0: repeated notes differ by {a0:.2f} cents (stock: equal)",
    )
    chk(
        a127 >= ANALOG_SPREAD_MIN_CENTS,
        f"ANALOG 127: repeated notes differ by only {a127:.2f} cents",
    )
    chk(
        ANALOG36_SPREAD_CENTS[0] <= a36 <= ANALOG36_SPREAD_CENTS[1],
        f"ANALOG 36: repeated notes differ by {a36:.2f} cents (127 before the scale: about 8)",
    )
    chk(
        back <= STOCK_SPREAD_MAX_CENTS,
        f"ANALOG back to 0: repeated notes differ by {back:.2f} cents",
    )
    ctx.check(not fails, "; ".join(fails))
