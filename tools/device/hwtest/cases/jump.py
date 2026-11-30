"""jump: core/direct-jump, a pattern picked while playing (SETTINGS > DIGIKIT > DIRECT JUMP), heard on the audio.

Pattern A01: XFADE on track 1 plays a 47 ms note (LEN 2, the 440 Hz head) on steps 1 to 15, none on step 16 (the gap marks the position).
Pattern A02: no trigs (silent). Every onset is placed on the step grid of the first one.

- OFF (stock): B picked on step 5 plays only after A's last step: A's notes go on to step 15, then silence.
- ON: B picked on step 5 silences A from the next step; A picked again goes on from the next step at the same position (the gap stays on
  step 16 of the grid, it does not restart at step 1).
- stress, at 120 BPM and at a tap tempo near 210 BPM: ten picks 40 to 110 ms apart; the last pick wins (A sounds on every step but 16, or B
  is silent) and no step of A is dropped after it.
"""

from __future__ import annotations

import random
from typing import Any

from tools.device.hwtest import audio
from tools.device.hwtest.scene import PLAY

ID = "jump"
TIMEOUT_S = 900
SLACK_STEPS = 0.35  # an onset may land this much of a step late (plus LATENCY_S)
LATENCY_S = 0.03
FAST_MAX = 0.7  # the tap tempo's step over the 120 BPM step
TAP_MS = 285  # a quarter note at about 210 BPM
SEED = 7


def grid(ons: list[float], t0: float, step: float) -> list[int]:
    return [round((t - t0) / step) for t in ons]


def onsets(x: Any) -> list[float]:
    return audio.band_onsets(audio.mono(x), 440, frame=240, rise=0.4)


def step_of(ctx: Any) -> tuple[float, float]:
    """(first onset, step) of pattern A playing alone."""
    x = ctx.s.play("steps", 2300, 2, tail_ms=100)
    ons = onsets(x)
    ctx.check(len(ons) >= 8, f"pattern A plays {len(ons)} notes in 2.3 s")
    d = sorted(b - a for a, b in zip(ons, ons[1:], strict=False))
    return ons[0], d[len(d) // 2]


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
                p.wait(wait * 1000)
            picks.append(pick(ctx, n))
        p.wait(max(0.0, t_play + length_steps * step - s.at()) * 1000)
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
    k = k_off = grid(ons, t0, step)
    ctx.check(
        max(k) >= 13 and not [i for i in k if 16 <= i <= 23],
        f"OFF: A should play to step 15 then stop (steps {k})",
    )
    ctx.dk.set_jump(True)
    ons, picks = scenario(ctx, "on", [(4.5, 2), (10.5, 1)], 24, step)
    t0 = ons[0]
    k = grid(ons, t0, step)
    after_b = [t for t in ons if picks[0] + step + late < t < picks[1]]
    ctx.check(
        not after_b,
        f"ON: A still played {len(after_b)} notes after B was picked (steps {k})",
    )
    back = [t for t in ons if t > picks[1]]
    ctx.check(
        bool(back) and back[0] - picks[1] <= step + late,
        f"ON: A did not come back on the next step (steps {k})",
    )
    kb = [i for t, i in zip(ons, k, strict=True) if t > picks[1]]
    ctx.check(
        15 not in kb and 16 in kb,
        f"ON: A did not go on at the same position (steps after the return {kb}; the gap belongs on 15)",
    )
    return {"off_steps": k_off, "on_steps": k, "picks": [round(x, 3) for x in picks]}


def stress(ctx: Any, name: str, step: float, last: int) -> dict[str, Any]:
    rnd = random.Random(SEED + last)
    plan, at = [], 3.2
    seq = [2, 1] * 5 if last == 1 else [1, 2] * 5
    for n in seq:
        plan.append((at, n))
        at += rnd.uniform(0.04, 0.11) / step
    ons, picks = scenario(ctx, name, plan, at + 10, step)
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


def run(ctx: Any) -> None:
    s, p = ctx.s, ctx.p
    s.reset_pattern(2)
    s.reset_pattern(1)
    s.track(1)
    s.src_page(1)
    p.knob("B", PLAY["FWD"])
    p.knob("F", 2 * 256, tol=256)
    s.trigs(list(range(1, 16)))
    _, step = step_of(ctx)
    ctx.metrics["step_s"] = round(step, 4)
    ctx.metrics["off_on"] = off_on(ctx, step)
    ctx.metrics["stress_120_last_a"] = stress(ctx, "stress-a", step, 1)
    ctx.metrics["stress_120_last_b"] = stress(ctx, "stress-b", step, 2)
    tap_tempo(ctx, TAP_MS)
    _, fast = step_of(ctx)
    ctx.metrics["fast_step_s"] = round(fast, 4)
    ctx.check(
        fast <= FAST_MAX * step,
        f"tap tempo did not speed up the pattern (step {fast * 1000:.0f} ms, was {step * 1000:.0f} ms)",
    )
    ctx.metrics["stress_fast_last_a"] = stress(ctx, "fast-a", fast, 1)
    ctx.metrics["stress_fast_last_b"] = stress(ctx, "fast-b", fast, 2)
    tap_tempo(
        ctx, step * 4000
    )  # back to the tempo of the start (the scratch project keeps it)
    _, back = step_of(ctx)
    ctx.metrics["tempo_back_step_s"] = round(back, 4)
    ctx.check(
        abs(back / step - 1) < 0.03,
        f"the tempo did not come back ({back * 1000:.0f} ms, was {step * 1000:.0f} ms)",
    )
