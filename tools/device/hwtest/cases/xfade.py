"""xfade: jrs/xfade on track 1 of the scratch project (the suite's test sample in SAMP slot 0: 0.25 s of 440 Hz, then 220 Hz).

- transport: a trig on step 1, PLAY / STOP cycles (short and long plays, short and long stops, single and double STOP) in FWD.L, FWD.L with XFD,
  REV.L with XFD, STRETCH, and FWD.L with every device-test setting on (VOICES 16, PARA TIME, ANALOG 127, DIRECT JUMP). Every PLAY must sound;
  a forward note must start from its first frame (the 440 Hz head). This is the STOP / PLAY silence seen on the device: a failing cycle
  writes the device's HEALTH, guard counters, settings and screen next to its WAV.
- crossfade: a held note in FWD.L over a short loop with XFD 64: no sample step above CLICK_MAX times the tone's own (the wraps are faded),
  also while STRT and LEN turn under the playhead (the change applies at the loop point).
- SPEED p-lock: a lock of SPEED on the trig (set from the Sound by read-back, lock_by_pair) gives the loop the locked period at the same
  pitch; again at VOICES 4 (a pool track), there also a TUNE lock (+12: the body an octave up).
- playhead: on SRC page 2 a playing note draws a narrow column over the waveform that moves and goes away after the note.
- SAMP (knob D, the stock SAMP): the same keys on XFADE and on the stock machine of track 2 draw the same sample list and select the same
  slot, and both tracks then play the same sample.
"""

from __future__ import annotations

from typing import Any

from tools.device.hwtest import audio, screen
from tools.device.hwtest.scene import PLAY

ID = "xfade"
TIMEOUT_S = 900
LOOP_LEVEL_MIN = (
    0.01  # peak of the loop 0.4 to 1.1 s after the onset (the emulator: about 0.4)
)
HEAD_RATIO_MIN = (
    3.0  # 440 Hz head over 220 Hz body in the first 0.2 s of a forward note
)
CLICK_MAX = 2.0  # worst 10 ms window's largest sample step over the median window's
SPEED_TOL = 96  # SPEED turns in 1/256 steps (dk_param_fine): within 96 raw of a unit; 64 * 256 +- 96 is still "0", the stretch off
# the TUNE pair leaves up to about 40 cents; a lost lock is 1200 off
TUNE_LOCK_TOL_CENTS = 100
RESTORE_TOL = 512  # two units
TUNE_ZERO = 64 * 256  # the Sound word of TUNE 0 (256 per semitone)
SPEED_ZERO = 64 * 256  # SPEED 0: no time stretch
# the lock: -12, the loop at 2^(-12/32) (period ratio 1.30), in the free range between the 1/2 and 1/4 bar stops
SPEED_LOCK = (64 - 12) * 256
SPEED_RATIO_TOL = 0.08  # the loop period with the lock over the one without, against the lock's 2^(12/32): the pair's residue and 10 ms frames
PITCH_TOL_CENTS = 60
PLAYHEAD_MAX_COLS = 4
SAMP_WORD = 28  # the Sound word of the stock SAMP (knob D)
# PLAY ms, the wait after STOP (ms), STOP presses (two: the hard stop): from xfade-transport.device.test.ts
CYCLES = [
    (1200, 800, 1),
    (2600, 800, 1),
    (1200, 3000, 1),
    (2600, 3000, 2),
    (1200, 60, 1),
    (1200, 150, 2),
]
CASES: list[dict[str, Any]] = [
    {"name": "fwdl", "play": "FWD.L", "xfd": 0, "speed": 64},
    {"name": "fwdl-xfd", "play": "FWD.L", "xfd": 64, "speed": 64},
    {"name": "revl-xfd", "play": "REV.L", "xfd": 64, "speed": 64},
    {"name": "stretch", "play": "FWD.L", "xfd": 0, "speed": 80},
    {
        "name": "all-settings",
        "play": "FWD.L",
        "xfd": 64,
        "speed": 64,
        "voices": 15,  # with track 2 at 1 (it keeps its voice), the other tracks DYN
        "para": 1,
        "analog": 127,
        "jump": True,
    },
]


def head_ratio(y: Any, at: int) -> float:
    s = y[at : at + int(0.2 * audio.RATE)]
    return audio.tone_amp(s, 440) / (audio.tone_amp(s, 220) + 1e-6)


def transport(ctx: Any) -> None:
    s, p, dk = ctx.s, ctx.p, ctx.dk
    report: dict[str, list[dict[str, float]]] = {}
    failures: list[str] = []
    for c in CASES:
        dk.reserve({1: c.get("voices", 1), 2: 1})
        dk.set_para(1, c.get("para", 0))
        dk.set_analog(1, c.get("analog", 0))
        dk.set_jump(c.get("jump", False))
        s.src_page(1)
        p.knob("B", PLAY[c["play"]])
        p.knob("C", c["xfd"] * 256)
        p.knob("G", c["speed"] * 256, tol=SPEED_TOL)
        levels = []
        for i, (play_ms, stop_ms, stops) in enumerate(CYCLES):
            x = s.play(f"{c['name']}-{i}", play_ms, stops, tail_ms=stop_ms)
            y = audio.mono(x)
            on = audio.onset(y)
            if on is None:
                level, head = 0.0, 0.0
            else:
                level = audio.peak(
                    y[on + int(0.4 * audio.RATE) : on + int(1.1 * audio.RATE)]
                )
                head = head_ratio(y, on)
            levels.append({"level": round(level, 4), "head": round(head, 2)})
            forward = c["play"] == "FWD.L" and c["speed"] == 64 and stop_ms >= 800
            if level < LOOP_LEVEL_MIN:
                failures.append(f"{c['name']} PLAY {i + 1}: silent (peak {level:.4f})")
                ctx.diagnose(f"{c['name']}-{i}")
            elif forward and head < HEAD_RATIO_MIN:
                failures.append(
                    f"{c['name']} PLAY {i + 1}: the note did not start from its first frame (head {head:.2f})"
                )
        report[c["name"]] = levels
    ctx.metrics["transport"] = report
    ctx.check(
        not failures,
        "; ".join(failures[:3])
        + (f" (+{len(failures) - 3} more)" if len(failures) > 3 else ""),
    )


def crossfade(ctx: Any) -> None:
    s, p, dk = ctx.s, ctx.p, ctx.dk
    dk.set_voices(1, 1)
    for f in (dk.set_para, dk.set_analog):
        f(1, 0)
    dk.set_jump(False)
    s.src_page(1)
    p.knob("B", PLAY["FWD.L"])
    p.knob("C", 64 * 256)
    p.knob("G", 64 * 256, tol=SPEED_TOL)
    p.knob("E", 48 * 256)  # STRT: the loop inside the 220 Hz body
    p.knob("F", 8 * 256)  # LEN: a short loop (about 0.19 s), many wraps

    def hold_and_turn() -> None:
        p.note(0, 60, 100)
        p.wait(1500)
        p.turn("E", 8)  # STRT under the playhead
        p.wait(800)
        p.turn("F", 8)  # LEN
        p.wait(800)
        p.off(0, 60)

    x = s.capture("xfd-loop", hold_and_turn, 300)
    y = audio.mono(x)
    on = audio.onset(y) or 0
    body = y[on + int(0.35 * audio.RATE) : on + int(3.0 * audio.RATE)]
    r = audio.click_ratio(body)
    f = audio.pitch(body)
    ctx.metrics["crossfade"] = {"click_ratio": round(r, 2), "pitch": round(f, 1)}
    ctx.check(audio.peak(body) > LOOP_LEVEL_MIN, "the held loop is silent")
    ctx.check(
        r <= CLICK_MAX,
        f"a click in the XFD loop or at a STRT/LEN change: step ratio {r:.2f} > {CLICK_MAX}",
    )
    ctx.check(
        abs(audio.cents(f, 220)) < PITCH_TOL_CENTS,
        f"the loop plays {f:.0f} Hz, not the 220 Hz body",
    )


def loop_period(y: Any) -> float:
    """The loop's period: the autocorrelation peak of the head share (440 Hz over 440 + 220 Hz, per 10 ms frame), which the amp decay does not
    change."""
    import numpy as np

    f = 480
    n = len(y) // f
    h = np.array([audio.tone_amp(y[i * f : (i + 1) * f], 440) for i in range(n)])
    b = np.array([audio.tone_amp(y[i * f : (i + 1) * f], 220) for i in range(n)])
    keep = (h + b) > 1e-4
    r = np.where(keep, h / (h + b + 1e-12), 0.0)
    r = r - r[keep].mean() if keep.any() else r
    lags = range(15, min(150, n // 2))
    ac = [float(np.dot(r[:-k], r[k:])) for k in lags]
    if not ac or max(ac) <= 0:
        return float("nan")
    return (15 + int(np.argmax(ac))) * f / audio.RATE


def lock_by_pair(
    ctx: Any, key: str, enc: str, lock: int, zero: int, tol: int
) -> list[int]:
    """A lock of LOCK (raw) on TRIG 1 through knob ENC, then the Sound back to ZERO. The value comes from the Sound word, which `knob` sets by
    read-back, not from a turn: how many counts of a turn on a held trig reach the lock depends on when they arrive (the remote paces them, the
    firmware's encoder filter holds back and speeds up counts), so a lock made by a turn alone is not repeatable. A turn up and back down on
    the held trig makes the lock at the Sound's value (plus the pair's small residue). Returns the counts the remote took."""
    s, p = ctx.s, ctx.p
    p.knob(enc, lock, tol=tol)
    p.tap("RECORD", after_ms=200)
    p.key("TRIG 1", True)
    p.wait(400)  # held long enough to edit the trig's locks
    # the pair twice: a turn that lands in the decoder's dead window after its clock wraps (panel.py, knob) is dropped
    took = [p.turn(enc, c, after_ms=300) for c in (32, -32, 32, -32)]
    p.wait(100)
    s.screenshot(f"{key}-held")
    p.key("TRIG 1", False)
    p.tap("RECORD", after_ms=200)
    # the Sound back near ZERO (within RESTORE_TOL: a fine knob's read-back turns need not settle closer after the lock), far from LOCK
    p.knob(enc, zero, tol=max(tol, RESTORE_TOL))
    return took


def tune_lock(ctx: Any, key: str = "tune_lock") -> None:
    """A TUNE lock of +12 on the trig plays the 220 Hz body an octave up (the other locked parameter next to SPEED, for the pool track)."""
    s = ctx.s
    s.src_page(1)
    took = lock_by_pair(ctx, key, "A", TUNE_ZERO + 12 * 256, TUNE_ZERO, 32)
    locked = s.play(f"{key}-lock", 2600, 2)
    fb = audio.pitch(audio.seg(locked, 0.5, 2.4), 300, 600)
    ctx.metrics[key] = {"pitch": round(fb, 1), "took": took}
    ctx.check(
        abs(audio.cents(fb, 440)) < TUNE_LOCK_TOL_CENTS,
        f"{key}: TUNE +12 p-lock: the body plays {fb:.0f} Hz, not 440",
    )


def speed_lock(ctx: Any, key: str = "speed_lock") -> None:
    """A SPEED lock (SPEED_LOCK, made by lock_by_pair) on the trig changes the loop's period, the pitch stays."""
    s, p = ctx.s, ctx.p
    s.src_page(1)
    p.knob("B", PLAY["FWD.L"])
    p.knob("C", 0)
    p.knob("E", 0)
    p.knob("F", 24 * 256)  # the loop holds the head and some body: about 0.56 s
    p.knob("G", SPEED_ZERO, tol=SPEED_TOL)
    base = s.play(f"{key}-base", 2600, 2)
    took = lock_by_pair(ctx, key, "G", SPEED_LOCK, SPEED_ZERO, SPEED_TOL)
    locked = s.play(f"{key}-lock", 2600, 2)
    a, b = loop_period(audio.mono(base)), loop_period(audio.mono(locked))
    ratio = b / a if a == a and b == b else float("nan")
    fb = audio.pitch(audio.seg(locked, 0.5, 2.4), 150, 300)
    ctx.metrics[key] = {
        "period": round(a, 3),
        "locked": round(b, 3),
        "ratio": round(ratio, 3),
        "pitch": round(fb, 1),
        "took": took,
    }
    want = 2 ** ((SPEED_ZERO - SPEED_LOCK) / 8192)  # 8192 raw per octave of speed
    ctx.check(
        abs(ratio - want) < SPEED_RATIO_TOL,
        f"{key}: SPEED p-lock: the loop period changed by {ratio:.2f}, the lock gives {want:.2f}",
    )
    ctx.check(
        abs(audio.cents(fb, 220)) < PITCH_TOL_CENTS,
        f"{key}: SPEED p-lock changed the pitch: {fb:.0f} Hz",
    )


def playhead(ctx: Any) -> None:
    s, p = ctx.s, ctx.p
    s.src_page(1)
    p.knob("F", 127 * 256)
    s.src_page(2)
    p.note(0, 60, 100)
    p.wait(400)
    a = s.screenshot("playhead-a")
    p.wait(500)
    b = s.screenshot("playhead-b")
    p.off(0, 60)
    p.wait(1500)
    c = s.screenshot("playhead-gone")
    gone = screen.changed_columns(a, c)
    moved = screen.changed_columns(a, b)
    head = sorted(
        set(gone) & set(moved)
    )  # the column of the first shot: it moved and it went away
    ctx.metrics["playhead"] = {"a_vs_after": gone, "a_vs_b": moved, "head": head}
    ctx.check(
        0 < len(head) <= PLAYHEAD_MAX_COLS,
        f"no playhead column (moved {moved[:8]}, gone {gone[:8]})",
    )
    ctx.check(
        max(moved) - min(moved) > PLAYHEAD_MAX_COLS,
        f"the playhead did not move (columns {moved[:8]})",
    )


def slot_of(ctx: Any) -> int | None:
    """The SAMP slot the last YES set on the active track (Sound word SAMP_WORD, read back from PARAM_CHANGE), or None (no change)."""
    got = [v for i, v in ctx.p.param_events() if i == SAMP_WORD]
    return got[-1] if got else None


def samp_list(ctx: Any) -> None:
    """Knob D is the stock SAMP: the same keys on XFADE (track 1) and the stock machine (track 2) draw the same list and select the same
    slot (the list reopened on it looks the same), and both tracks then play the same sample."""
    s, p = ctx.s, ctx.p
    side: dict[int, dict[str, Any]] = {}
    for t in (1, 2):
        s.track(t)
        s.stock_page()
        p.watch()
        p.param_events()
        p.tap(
            "ENCODER D push", hold_ms=80, after_ms=600
        )  # the stock list, on the track's slot
        p.taps("UP", 20, after_ms=50)  # its top
        p.wait(200)
        opened = p.shot()
        p.tap("DOWN", after_ms=300)  # the row after the top
        listed = p.shot()
        p.tap("YES", after_ms=600)
        slot = slot_of(ctx)
        p.tap(
            "ENCODER D push", hold_ms=80, after_ms=600
        )  # again: the list opens on the slot YES selected
        again = p.shot()
        p.tap("NO", after_ms=500)
        side[t] = {"open": opened, "down": listed, "again": again, "slot": slot}
        s.screenshot(f"samp-t{t}")
    xs, os_ = side[1], side[2]
    ctx.metrics["samp_slots"] = [xs["slot"], os_["slot"]]
    ctx.check(
        screen.bar(xs["open"]) == ctx.p.marks.get("samples"),
        "a click on D does not open the stock sample list on XFADE",
    )

    def same(k: str) -> bool:
        return screen.region_hash(xs[k], 46, 0, 128, 64) == screen.region_hash(
            os_[k], 46, 0, 128, 64
        )

    ctx.check(
        same("open") and same("down"),
        "XFADE draws the sample list differently from the stock machine",
    )
    ctx.check(
        same("again")
        and (None in (xs["slot"], os_["slot"]) or xs["slot"] == os_["slot"]),
        f"XFADE and the stock machine select different slots (PARAM_CHANGE {ctx.metrics['samp_slots']})",
    )
    fx = s.note_capture("samp-xfade", [(0, 60, 100)], 600)
    fo = s.note_capture("samp-oneshot", [(1, 60, 100)], 600)
    a, b = audio.peak(audio.mono(fx)), audio.peak(audio.mono(fo))
    px_, po = (
        audio.pitch(audio.seg(fx, 0.05, 0.25)),
        audio.pitch(audio.seg(fo, 0.05, 0.25)),
    )
    ctx.metrics["samp_play"] = {
        "xfade": [round(a, 4), round(px_, 1)],
        "oneshot": [round(b, 4), round(po, 1)],
    }
    ctx.check(
        a > 0.005 and b > 0.005,
        f"on the same slot XFADE peaks {a:.4f}, the stock machine {b:.4f}: one is silent",
    )
    ctx.check(
        abs(audio.cents(px_, po)) < 50,
        f"on the same slot XFADE plays {px_:.0f} Hz, the stock machine {po:.0f} Hz",
    )
    s.track(1)


def run(ctx: Any) -> None:
    s = ctx.s
    s.reset_pattern(1)
    s.track(1)
    s.trigs([1])
    for part in (transport, crossfade, speed_lock, playhead, samp_list):
        if not ctx.args.part or part.__name__ in ctx.args.part:
            part(ctx)
    if not ctx.args.part or "speed_lock" in ctx.args.part:
        # the same lock on a pool track (VOICES 4: core/voice-pool's note-list guards act there), on a fresh trig
        s.reset_pattern(1)
        s.track(1)
        s.trigs([1])
        ctx.dk.reserve({1: 4})
        try:
            speed_lock(ctx, "speed_lock_pool")
            tune_lock(ctx, "tune_lock_pool")
        finally:
            ctx.dk.set_voices(1, 1)
