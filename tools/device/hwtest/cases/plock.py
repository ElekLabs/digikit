"""plock: core/plock-class-step, the octave snap of TUNE in a p-lock (XFADE on track 1, its page 1, knob A is the stock TUNE).

- trig + FUNC + TUNE (grid recording, TRIG 1 held): every detent moves the lock one octave (the note's pitch doubles), up to 5 octaves,
  where further events keep it (no ERR: the note still plays there); down again one octave per detent;
- TRK + FUNC + TUNE (no lock on the trig): one octave; TRK + TUNE without FUNC: a fine step, not an octave;
- the same trig lock at VOICES 4 (a pool track of core/voice-pool);
- TUNE SNAP SEMI (SETTINGS > DIGIKIT): trig + FUNC + TUNE moves the lock one semitone a detent; back to OCT after;
- FUNC + TUNE without a trig (the stock path): the Sound word moves by an octave (PARAM_CHANGE).

One detent: the firmware's FUNC lead-in (one count, 600 ms), then 4-count events 150 ms apart until the TUNE widget changes (the firmware's
encoder filter takes a varying number of events). The lock is read from the pitch of the note it plays (the note loops a part of the 220 Hz
body, so it sounds up to 5 octaves up).
"""

from __future__ import annotations

from typing import Any

from tools.device.hwtest import audio, screen
from tools.device.hwtest.scene import PLAY

ID = "plock"
TIMEOUT_S = 600
OCTAVE_CENTS_TOL = (
    25  # a lock is on an octave when its pitch is within this of 1200 k cents
)
TOP = 60  # TUNE ends 60 semitones up
TRIES = 10  # 4-count encoder events (150 ms apart) until the widget changes
PAST_END = 4  # events past the range end
TUNE_WORD_OCTAVE = 12 * 256
TUNE_CENTER = 64 * 256  # the Sound word of TUNE 0


def note_pitch(ctx: Any, name: str) -> float:
    x = ctx.s.play(name, 900, 2, tail_ms=100)
    y = audio.mono(x)
    on = audio.onset(y)
    if on is None:
        return float("nan")
    return audio.pitch(
        y[on + int(0.15 * audio.RATE) : on + int(0.55 * audio.RATE)], 30, 16000
    )


def tune_value(frame: bytes) -> str:
    """The value text of the TUNE widget (page 1, knob A): the label TUNE, or the held trig's lock such as 12.00."""
    return screen.region_hash(frame, 20, 31, 48, 38)


def hold_turn(
    ctx: Any, hold: list[str], sign: int, grid: bool, until: Any
) -> list[str]:
    """Hold HOLD (in order; in grid recording when GRID), after the FUNC lead-in turn A by 4-count events towards SIGN until UNTIL(the
    widget values seen so far) holds, let go. A held trig let go without an edit is removed by the firmware: the caller checks the change."""
    p = ctx.p
    ctx.s.src_page(1)  # after PLAY / STOP the page must have the focus again
    if grid:
        p.tap("RECORD", after_ms=200)
    for k in hold:
        p.key(k, True)
        p.wait(40)
    seen: list[str] = []
    try:
        p.wait(100)
        if "FUNC" in hold:
            p.turn("A", sign, after_ms=600)  # the FUNC lead-in: writes nothing
        for _ in range(TRIES + PAST_END):
            p.turn("A", 4 * sign, after_ms=150)
            seen.append(tune_value(p.shot()))
            if until(seen):
                break
        p.wait(100)
    finally:
        for k in reversed(hold):
            p.key(k, False)
        p.wait(200)
        if grid:
            p.tap("RECORD", after_ms=200)
    return seen


def changed(seen: list[str]) -> bool:
    """The widget changed on this event. The first event only shows the widget's value view (it switches from the label or from the Sound's
    value), so a change counts from the second event on; the firmware's encoder filter takes no earlier event anyway."""
    return len(seen) >= 2 and seen[-1] != seen[-2]


def step(
    ctx: Any, hold: list[str], sign: int, grid: bool, base: float, want: int, what: str
) -> int:
    """One detent (HOLD + TUNE towards SIGN, until the widget changes); the note must then play WANT octaves above BASE."""
    seen = hold_turn(ctx, hold, sign, grid, changed)
    ctx.check(changed(seen), f"{what}: the widget did not change in {len(seen)} events")
    k = octaves(ctx, note_pitch(ctx, what.replace(" ", "-")), base, what)
    ctx.check(
        k == want,
        f"{what}: the note plays {k} octaves from the base, expected {want} (one per detent)",
    )
    return k


def octaves(ctx: Any, f: float, ref: float, what: str) -> int:
    ctx.check(f == f, f"{what}: the note does not sound (ERR, or the trig was lost)")
    c = audio.cents(f, ref)
    k = round(c / 1200)
    ctx.check(
        abs(c - 1200 * k) <= OCTAVE_CENTS_TOL,
        f"{what}: {c:.0f} cents from the base, not whole octaves",
    )
    return k


def run(ctx: Any) -> None:
    s, p = ctx.s, ctx.p
    m = ctx.metrics
    s.reset_pattern(1)
    s.track(1)
    s.src_page(1)
    p.knob("B", PLAY["FWD.L"])
    p.knob("C", 0)
    p.knob("E", 64 * 256, tol=256)  # STRT: the loop in the 220 Hz body
    p.knob("F", 16 * 256, tol=256)
    s.trigs([1])
    s.src_page(1)
    base = note_pitch(ctx, "base")
    ctx.check(base == base, "the trig does not sound")
    m.update(base=round(base, 1), up=[])
    # TRK + FUNC + TUNE on the unlocked trig: one octave down; TRK + TUNE: a fine step
    k = step(ctx, ["TRK", "FUNC"], -1, False, base, -1, "TRK + FUNC + TUNE")
    hold_turn(ctx, ["TRK"], 1, False, changed)
    f = note_pitch(ctx, "trk-fine")
    c = audio.cents(f, base / 2)
    m["trk_fine_cents"] = round(c, 1)
    ctx.check(
        f == f and 0 < abs(c) < 600, f"TRK + TUNE: {c:.0f} cents, not a fine step"
    )
    # the locks start from the Sound's TUNE 0 again
    s.reset_pattern(1)
    s.track(1)
    s.src_page(1)
    p.knob("B", PLAY["FWD.L"])
    p.knob("C", 0)
    p.knob("E", 64 * 256, tol=256)
    p.knob("F", 16 * 256, tol=256)
    s.trigs([1])
    k = 0
    while k < TOP // 12:
        k = step(ctx, ["TRIG 1", "FUNC"], 1, True, base, k + 1, f"lock up {k + 1}")
        m["up"].append(k)
    # past the end: more events keep the lock at the end (no ERR: the note plays)
    hold_turn(ctx, ["TRIG 1", "FUNC"], 1, True, lambda seen: len(seen) >= PAST_END)
    k = octaves(ctx, note_pitch(ctx, "lock-past-end"), base, "past the end")
    m["past_end"] = k
    ctx.check(
        k == TOP // 12,
        f"past the end the note plays {k} octaves up, expected {TOP // 12}",
    )
    k = step(ctx, ["TRIG 1", "FUNC"], -1, True, base, k - 1, "lock down")
    # the same lock on a pool track (VOICES 4 reserved: core/voice-pool's note-list guards act there): one octave up and down again
    ctx.dk.reserve({1: 4})
    try:
        k = step(ctx, ["TRIG 1", "FUNC"], 1, True, base, k + 1, "pool lock up")
        k = step(ctx, ["TRIG 1", "FUNC"], -1, True, base, k - 1, "pool lock down")
    finally:
        ctx.dk.set_voices(1, 1)
    # TUNE SNAP SEMI: the lock steps one semitone a detent (from the octave the lock is on), down again; then OCT
    ctx.dk.set_snap(True)
    try:
        semis: list[float] = []
        for sign, want in ((1, 1), (1, 2), (-1, 1)):
            seen = hold_turn(ctx, ["TRIG 1", "FUNC"], sign, True, changed)
            ctx.check(
                changed(seen),
                f"SEMI {sign:+d}: the widget did not change in {len(seen)} events",
            )
            f = note_pitch(ctx, f"semi-{len(semis)}")
            ctx.check(f == f, "SEMI: the note does not sound")
            c = audio.cents(f, base * 2**k)
            semis.append(round(c, 1))
            ctx.check(
                abs(c - 100 * want) <= OCTAVE_CENTS_TOL,
                f"SEMI: {c:.0f} cents from the lock's octave, expected {100 * want} (one semitone a detent)",
            )
        m["semi_cents"] = semis
        step(ctx, ["TRIG 1", "FUNC"], -1, True, base, k, "SEMI down to the octave")
    finally:
        ctx.dk.set_snap(False)
    # FUNC + TUNE without a trig: the Sound word moves by an octave (or snaps onto one)
    p.watch()
    p.key("FUNC", True)
    got: list[tuple[int, int]] = []
    try:
        p.turn("A", 1, after_ms=600)
        for _ in range(TRIES):
            p.turn("A", 4, after_ms=150)
            got = [(old, new) for _, _, old, new in p.param_changes()]
            if got:
                break
    finally:
        p.key("FUNC", False)
    ctx.check(bool(got), "FUNC + TUNE: no PARAM_CHANGE")
    m["func_tune_word"] = got
    old, new = got[0][0], got[-1][1]
    ctx.check(
        new - old == TUNE_WORD_OCTAVE or (new - TUNE_CENTER) % TUNE_WORD_OCTAVE == 0,
        f"FUNC + TUNE: the Sound word went {old} -> {new}, not an octave",
    )
