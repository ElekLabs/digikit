"""jump: core/direct-jump, a pattern picked while playing (SETTINGS > DIGIKIT > DIRECT JUMP), heard on the audio.

Pattern A01: XFADE on track 1 plays a 23 ms note (LEN 1, the 440 Hz head) on steps 1 to 15, none on step 16 (the gap marks the position).
Pattern A02: A01 copied without trigs (the same kit, silent). Every onset is placed on the step grid of the first one. The checks look at steps 1 to 16 only: a scratch pattern may be longer (the
emulator's is 32 steps), and its steps after 16 have no trigs.

- OFF (stock): B picked on step 5 plays only after A's last step: A's notes go on to step 15, then silence.
- ON: B picked on step 5 silences A from the next or second step; A picked again goes on within two steps at the same position (the gap stays on
  step 16 of the grid, it does not restart at step 1).
- stress, at 120 BPM and at a tap tempo near 210 BPM: ten picks 40 to 110 ms apart; the last pick wins (A sounds on every step but 16, or B
  is silent) and no step of A is dropped after it.
- kit switch: the same ON jumps with B's track 1 on the stock sample machine (A01's copy otherwise, same tempo): A's XFADE track must
  sound again after the return. Every B is a copy of A01, so B keeps A's tempo (a pattern has its own tempo).
"""

from __future__ import annotations

import math
import random
from typing import Any

from tools.device.hwtest import audio
from tools.device.hwtest.scene import PLAY, SILENT, Fail

ID = "jump"
TIMEOUT_S = 900
SLACK_STEPS = 0.35  # an onset may land this much of a step late (plus LATENCY_S)
LATENCY_S = 0.03
FAST_MAX = 0.7  # the tap tempo's step over the starting step
FAST_MIN = 0.3
TAP_MS = 285  # a quarter note at about 210 BPM
SEED = 7
PICKS = (
    10  # picks of a stress run (fewer when they would not fit before LAST_PICK_STEP)
)
LAST_PICK_STEP = 9.0
PICK_S = (
    0.08  # the keys of one pick (PTN down, TRIG down and up, PTN up) at the input pace
)


def grid(ons: list[float], t0: float, step: float) -> list[int]:
    """The step of each onset; a step with swing sounds late (up to about half a step), never early."""
    return [math.floor((t - t0) / step + 0.25) for t in ons]


def onsets(x: Any) -> list[float]:
    return audio.band_onsets(audio.mono(x), 440, frame=240, rise=0.4)


def step_of(ctx: Any) -> tuple[float, float]:
    """(first onset, step) of pattern A playing alone."""
    x = ctx.s.play("steps", 2300, 2, tail_ms=100)
    ons = onsets(x)
    ctx.check(len(ons) >= 8, f"pattern A plays {len(ons)} notes in 2.3 s")
    # the mean spacing: a project with swing alternates long and short steps
    return ons[0], (ons[-1] - ons[0]) / (len(ons) - 1)


def pick(ctx: Any, n: int) -> float:
    """PTN + TRIG N while playing; the time of the press in the capture."""
    p = ctx.p
    p.key("PTN", True)
    p.wait(20)
    t = ctx.s.at()
    p.key(f"TRIG {n}", True)
    p.wait(40)
    p.key(f"TRIG {n}", False)
    p.key("PTN", False)
    return t


def scenario(
    ctx: Any, name: str, plan: list[tuple[float, int]], length_steps: float, step: float
) -> tuple[list[float], list[float]]:
    """PLAY, then the picks of PLAN ((steps after PLAY, pattern)) and stop after LENGTH_STEPS; (onsets, pick times)."""
    s, p = ctx.s, ctx.p
    picks: list[float] = []

    def run() -> None:
        t_play = s.at()
        p.tap("PLAY", hold_ms=40, after_ms=0)
        for at, n in plan:
            wait = t_play + at * step - s.at()
            if wait > 0:
                p.wait(wait * 1000 / s.rate)
            picks.append(pick(ctx, n))
        p.wait(max(0.0, t_play + length_steps * step - s.at()) * 1000 / s.rate)
        p.tap("STOP", after_ms=50)
        p.tap("STOP", after_ms=50)

    x = s.capture(name, run, 200)
    s.pattern(1)
    return onsets(x), picks


def off_on(ctx: Any, step: float) -> dict[str, Any]:
    late = SLACK_STEPS * step + LATENCY_S
    ctx.dk.set_jump(False)
    ons, picks = scenario(ctx, "off", [(4.5, 2)], 24, step)
    t0 = ons[0]
    k = k_off = grid(
        ons, t0, step
    )  # (a pattern longer than 16 steps is silent after step 16 anyway)
    ctx.metrics["off"] = {
        "steps": k,
        "picks_in_steps": [round((x - t0) / step, 2) for x in picks],
    }
    ctx.check(
        max(k) >= 13 and not [i for i in k if 16 <= i <= 23],
        f"OFF: A should play to step 15 then stop (steps {k})",
    )
    ctx.dk.set_jump(True)
    ons, picks = scenario(ctx, "on", [(4.5, 2), (9.5, 1)], 16, step)
    t0 = ons[0]
    k = grid(ons, t0, step)
    ctx.metrics["on"] = {
        "steps": k,
        "picks_in_steps": [round((x - t0) / step, 2) for x in picks],
    }
    after_b = [
        t for t in ons if picks[0] + 2 * step + late < t < picks[1]
    ]  # the next or the second step
    ctx.check(
        not after_b,
        f"ON: A still played {len(after_b)} notes after B was picked (steps {k})",
    )
    back = [t for t in ons if t > picks[1]]
    ctx.check(
        bool(back) and back[0] - picks[1] <= 2 * step + late,
        f"ON: A did not come back on the next step (steps {k})",
    )
    kb = [i for t, i in zip(ons, k, strict=True) if t > picks[1]]
    ctx.check(
        bool(kb) and [i for i in kb if i < 16] == list(range(kb[0], 15)),
        f"ON: A did not go on at the same position (steps after the return {kb}: expected {kb[0] if kb else '?'}..14, the gap on 15)",
    )
    return {"off_steps": k_off, "on_steps": k, "picks": [round(x, 3) for x in picks]}


def stress(ctx: Any, name: str, step: float, last: int) -> dict[str, Any]:
    rnd = random.Random(SEED + last)
    times: list[float] = []
    at = 2.2
    while (
        len(times) < PICKS and at < LAST_PICK_STEP
    ):  # every pick and the steps after the last inside steps 1 to 16
        times.append(at)
        at += (
            max(rnd.uniform(0.04, 0.11), PICK_S) / step
        )  # a pick takes PICK_S of key presses itself
    seq = [
        last if (len(times) - i) % 2 == 1 else 3 - last for i in range(len(times))
    ]  # alternating, ending on LAST
    plan = list(zip(times, seq, strict=True))
    ons, picks = scenario(ctx, name, plan, 16, step)
    t0 = ons[0]
    k = grid(ons, t0, step)
    settle = picks[-1] + step + SLACK_STEPS * step + LATENCY_S
    tail = [i for t, i in zip(ons, k, strict=True) if t > settle]
    if last == 2:
        ctx.check(
            not tail, f"{name}: the last pick (B, silent) lost: A played steps {tail}"
        )
    else:
        ctx.check(
            bool(tail), f"{name}: the last pick (A) lost: silence after the picks"
        )
        want = [i for i in range(tail[0], tail[-1] + 1) if i % 16 != 15]
        missing = sorted(set(want) - set(tail))
        ctx.check(not missing, f"{name}: dropped steps {missing} after the last pick")
    return {"picks": len(picks), "tail_steps": tail}


def tap_tempo(ctx: Any, ms: float) -> None:
    p = ctx.p
    p.key("FUNC", True)
    try:
        for _ in range(6):
            p.tap("TEMPO", hold_ms=30, after_ms=ms - 30)
    finally:
        p.key("FUNC", False)
    p.wait(300)
    p.tap("NO", after_ms=200)


def copy_to_b(ctx: Any, clear: bool = False) -> None:
    """A02 becomes a copy of A01 (kit, tempo, length: a jump changes only the sequence); with CLEAR its trigs are cleared (FUNC + PLAY) and
    it is checked silent."""
    s, p = ctx.s, ctx.p
    p.key("PTN", True)
    p.wait(100)
    p.combo("FUNC", "RECORD", after_ms=300)  # copy the pattern
    p.key("PTN", False)
    p.wait(200)
    s.pattern(2)
    p.key("PTN", True)
    p.wait(100)
    p.combo("FUNC", "STOP", after_ms=300)  # paste it
    p.key("PTN", False)
    p.wait(200)
    if clear:
        p.combo("FUNC", "PLAY", after_ms=500)
        x = s.play("b-cleared", 700)
        ctx.check(
            audio.peak(audio.mono(x)) < SILENT,
            "A02 is not silent after clearing its copy of A01",
        )
    s.pattern(1)


def kit_switch(ctx: Any, step: float) -> dict[str, Any]:
    """ON, B with another kit: A01's copy (same tempo and length, no trigs) whose track 1 is the stock sample machine (machine list row 0)
    instead of XFADE. After B and back, A's XFADE track must sound on the steps that follow."""
    s, p = ctx.s, ctx.p
    copy_to_b(ctx, clear=True)
    s.pattern(2)
    s.track(1)
    p.combo("FUNC", "SRC", after_ms=400)  # the machine list
    p.taps("UP", 16, after_ms=50)  # row 0: the stock sample machine
    p.tap("YES", after_ms=300)
    p.tap("YES", after_ms=600)
    s.home()
    s.pattern(1)
    ons, picks = scenario(ctx, "kit-switch", [(4.5, 2), (9.5, 1)], 16, step)
    k = grid(ons, ons[0], step)
    back = [i for t, i in zip(ons, k, strict=True) if t > picks[1]]
    out = {"steps": k, "after_return": back}
    ctx.metrics["kit_switch"] = out
    ctx.check(
        bool(back) and [i for i in back if i < 16] == list(range(back[0], 15)),
        f"after a jump to a pattern with another kit and back, A sounds on steps {back} only (expected {back[0] if back else '?'}..14)",
    )
    return out


def setup_a(ctx: Any, copy: bool = False) -> None:
    """A01 from the temp area: XFADE FWD with LEN 1 (23 ms notes, short enough at the fast tempo), trigs on steps 1 to 15; with COPY, A02
    becomes A01 without trigs first."""
    s, p = ctx.s, ctx.p
    s.reset_pattern(1)
    s.track(1)
    s.src_page(1)
    p.knob("B", PLAY["FWD"])
    p.knob("F", 1 * 256, tol=128)
    if copy:
        copy_to_b(ctx)
    s.trigs(list(range(1, 16)))


def run(ctx: Any) -> None:
    setup_a(ctx, copy=True)
    _, step = step_of(ctx)
    ctx.metrics["step_s"] = round(step, 4)
    fails: list[str] = []

    def part(name: str, f: Any, *a: Any) -> None:
        try:
            ctx.metrics[name] = f(*a)
        except Fail as e:
            fails.append(str(e))
            ctx.s.stop()
            ctx.s.pattern(1)

    part("off_on", off_on, ctx, step)
    part("stress_120_last_a", stress, ctx, "stress-a", step, 1)
    part("stress_120_last_b", stress, ctx, "stress-b", step, 2)

    def fast_part() -> dict[str, Any]:
        tap_tempo(ctx, TAP_MS)
        copy_to_b(
            ctx, clear=True
        )  # B at the new tempo too (a pattern keeps its own tempo)
        _, fast = step_of(ctx)
        ctx.check(
            FAST_MIN * step <= fast <= FAST_MAX * step,
            f"tap tempo: step {fast * 1000:.0f} ms, wanted {FAST_MIN * step * 1000:.0f} to {FAST_MAX * step * 1000:.0f} ms",
        )
        return {
            "step_s": round(fast, 4),
            "last_a": stress(ctx, "fast-a", fast, 1),
            "last_b": stress(ctx, "fast-b", fast, 2),
        }

    part("fast", fast_part)

    def tempo_back() -> float:
        # the tempo of the start: FUNC + NO reloads a pattern tempo; a project tempo is tapped back
        setup_a(ctx)
        _, back = step_of(ctx)
        if abs(back / step - 1) >= 0.03:
            tap_tempo(ctx, step * 4000)
            _, back = step_of(ctx)
        ctx.check(
            abs(back / step - 1) < 0.03,
            f"the tempo did not come back ({back * 1000:.0f} ms, was {step * 1000:.0f} ms): set it by hand",
        )
        return round(back, 4)

    part("tempo_back_step_s", tempo_back)
    part("kit_switch", kit_switch, ctx, step)  # last: it reloads A02 with its own kit
    ctx.check(not fails, "; ".join(fails))
