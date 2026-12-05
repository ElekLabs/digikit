"""`--learn-marks` (emulator only): walk the screens the suite checks before it presses a key that changes something, and record their marks."""

from __future__ import annotations

from typing import Any


def run(ctx: Any) -> None:
    dk, p, s = ctx.dk, ctx.p, ctx.s
    dk.open()  # settings.digikit (the SETTINGS row) and the DIGIKIT title
    for name in ("jump", "voices", "para", "analog"):
        dk.goto(name)
    for name in ("voices", "para", "analog"):
        dk.goto(name)
        p.tap("YES", after_ms=600)
        p.mark(name, "title")
        if name == "para":
            p.tap("YES", after_ms=500)
            p.mark("para.choice", "dialog")
            p.tap("NO", after_ms=300)
        if name == "voices":
            p.tap("YES", after_ms=600)  # the value list of TRACK 1
            p.mark("voices.list", "list")
            p.tap("NO", after_ms=400)
        p.tap("NO", after_ms=400)
    dk.goto("snap")
    p.tap("YES", after_ms=500)  # the TUNE SNAP pop-up
    p.mark("snap.choice", "dialog")
    p.tap("NO", after_ms=300)
    dk.close()
    s.track(1)
    s.src_page(1)
    s.screenshot("learn-xfade-p1")
    s.src_page(2)
    s.screenshot("learn-xfade-p2")
    s.src_page(1)
    p.tap("ENCODER D push", hold_ms=80, after_ms=600)  # the stock sample list
    p.mark("samples", "bar")
    s.screenshot("learn-samples")
    p.tap("NO", after_ms=400)
