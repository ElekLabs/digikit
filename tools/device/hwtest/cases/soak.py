"""soak: dense playback for --soak minutes (default 1): pattern A01 with XFADE (FWD.L, XFD 64, VOICES 16, PARA TIME) on every step of track 1
and track 2 on every step, six-note chords on track 1 every two seconds, while the log is read every POLL_S.

Pass: no fault event and no guard counter change (the run stops at once on one), HEALTH dsp_max_pct below DSP_MAX_PCT, no dropout (a 50 ms
window of the capture below DROPOUT_RMS while it plays), and on the device no USB audio overflow.
"""

from __future__ import annotations

from typing import Any

from tools.device.hwtest import audio
from tools.device.hwtest.scene import PLAY

ID = "soak"
TIMEOUT_S = 300  # plus the soak minutes
DSP_MAX_PCT = 85.0
DROPOUT_RMS = 1e-4
CHUNK_S = 20  # one capture file per chunk
POLL_S = 5
CHORD = [48, 52, 55, 59, 62, 66]


def run(ctx: Any) -> None:
    s, p, dk = ctx.s, ctx.p, ctx.dk
    s.reset_pattern(1)
    dk.reserve({1: 15, 2: 1})  # track 2 keeps its voice, the other tracks DYN
    dk.set_para(1, 1)
    s.track(1)
    s.src_page(1)
    p.knob("B", PLAY["FWD.L"])
    p.knob("C", 64 * 256, tol=256)
    s.trigs(list(range(1, 17)))
    s.track(2)
    s.trigs(list(range(1, 17)))
    total = ctx.args.soak * 60
    dropouts, chunks, dsp = 0, 0, []
    overflows0 = ctx.t.overflows
    p.tap("PLAY", after_ms=500)
    try:
        done = 0.0
        while done < total:
            span = min(CHUNK_S, total - done)

            def play_chunk(span: float = span) -> None:
                t = 0.0
                while t < span:
                    for n in CHORD:
                        p.note(0, n, 90)
                    p.wait(1000)
                    for n in CHORD:
                        p.off(0, n)
                    p.wait(1000)
                    t += 2
                    if int(t) % POLL_S == 0:
                        ctx.log.poll()
                        bad = ctx.health.anomalies()
                        ctx.check(not bad, "; ".join(bad))
                        if (
                            ctx.health.last
                            and ctx.health.last.get("dsp_max_pct") is not None
                        ):
                            dsp.append(ctx.health.last["dsp_max_pct"])

            x = s.capture(f"soak-{chunks:02d}", play_chunk)
            y = audio.mono(x)[int(0.2 * audio.RATE) :]
            w = int(0.05 * audio.RATE)
            n = len(y) // w
            quiet = sum(
                audio.rms(y[i * w : (i + 1) * w]) < DROPOUT_RMS for i in range(n)
            )
            dropouts += quiet
            chunks += 1
            done += span
    finally:
        s.stop()
        p.all_off()
    ctx.metrics.update(
        minutes=ctx.args.soak,
        dropouts=dropouts,
        dsp_max=max(dsp, default=None),
        overflows=ctx.t.overflows - overflows0,
    )
    ctx.check(dropouts == 0, f"{dropouts} silent 50 ms windows while playing")
    ctx.check(
        ctx.t.overflows == overflows0,
        f"{ctx.t.overflows - overflows0} USB audio input overflows",
    )
    ctx.check(
        max(dsp, default=0) < DSP_MAX_PCT,
        f"HEALTH dsp_max_pct {max(dsp, default=0)} >= {DSP_MAX_PCT}",
    )
    ctx.check(bool(dsp), "no HEALTH event during the soak")
