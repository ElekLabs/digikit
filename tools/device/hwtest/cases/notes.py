"""notes: note lists (core/voice-pool) with live recording over MIDI on track 2 (a stock sample machine with a pitched sample), VOICES 4.

- a chord recorded on the pattern's first step, then a bass note overdubbed on the same step on the next pass: playback has all four notes
  (the chord stays);
- the bass, recorded at velocity 50 against the chord's 100, plays well below the chord's level (its own velocity);
- the times the bass and the chord sound are recorded (metrics), not checked: on this rig the bass's tone decays over about a second after
  its gate (the chord's ends at once), so a half-peak time does not show its length; the per-note length is proven by the device test
  (runtime/platform/voice-pool/tests/note-list.device.test.ts, PCM per note).
"""

from __future__ import annotations

from typing import Any

from tools.device.hwtest import audio

ID = "notes"
TIMEOUT_S = 300
CHORD = [60, 64, 67]
BASS = 48
BASS_RATIO = (0.04, 0.5)  # velocity 50 against 100 on the stock 40 dB curve: about 0.16


def hz(f0: float, n: int) -> float:
    return f0 * 2 ** ((n - 60) / 12)


def sounding(x: Any, f: float) -> tuple[float, float]:
    """Seconds the tone F stays at or above half its peak (50 ms windows, 5 ms hops), and the peak. The test sample plays an octave up for its
    first 0.25 s, so the holds are long enough for its body (F) to sound."""
    y = audio.mono(x)
    win, hop = int(0.05 * audio.RATE), int(0.005 * audio.RATE)
    env = [audio.tone_amp(y[i : i + win], f) for i in range(0, len(y) - win, hop)]
    pk = max(env, default=0.0)
    return sum(1 for v in env if pk and v >= pk / 2) * 0.005, pk


def run(ctx: Any) -> None:
    s, dk = ctx.s, ctx.dk
    m = ctx.metrics
    s.reset_pattern(1)
    dk.reserve({2: 4})  # tracks 16, 15 and 14 go to DYN to leave room
    try:
        x = s.note_capture("base", [(1, 60, 100)], 600)
        f0 = audio.pitch(audio.seg(x, 0.3, 0.5), 40, 12000)
        ctx.check(
            f0 == f0, "track 2: note 60 does not sound (it needs a pitched sample)"
        )

        def rec(notes: list[int], vel: int, hold_ms: float) -> None:
            s.p.combo(
                "RECORD", "PLAY", after_ms=40
            )  # live recording from the first step
            for n in notes:
                s.p.note(1, n, vel)
            s.p.wait(hold_ms)
            for n in notes:
                s.p.off(1, n)
            s.p.wait(600)
            s.stop()

        rec(CHORD, 100, 1200)
        rec([BASS], 50, 400)
        x = s.play("notes-play", 1800)
        y = audio.seg(x, 0.0, 1.7)
        present = audio.tones_present(
            y, [hz(f0, n) for n in [BASS, *CHORD]], rel_db=-40
        )
        m["present"] = present
        ctx.check(
            all(present),
            f"chord and overdubbed bass: tones present {present} (bass, C, E, G)",
        )
        bass_s, bass_pk = sounding(y, hz(f0, BASS))
        chord_s, chord_pk = sounding(y, hz(f0, 60))
        ratio = bass_pk / max(chord_pk, 1e-9)
        m["bass"] = {"ratio": round(ratio, 3), "bass_s": bass_s, "chord_s": chord_s}
        ctx.check(
            BASS_RATIO[0] <= ratio <= BASS_RATIO[1],
            f"the bass at velocity 50 plays at {ratio:.3f} of the chord's level",
        )
    finally:
        dk.set_voices(2, 1)
