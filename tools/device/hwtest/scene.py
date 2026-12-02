"""The scratch project, driven from the panel: patterns, tracks, trigs, the XFADE pages, transport and captures. Shared by every test.

The suite works in pattern A01 (and A02 for DIRECT JUMP) of the loaded scratch project. `reset_pattern` gives a test a known start without
knowing what the last run left: FUNC + NO reloads the pattern (kit included) from the temp area, which holds what the project loaded with,
and FUNC + PLAY clears its sequence (the sounds stay); a short PLAY checks that it is silent.
"""

from __future__ import annotations

from collections.abc import Callable
from pathlib import Path
from typing import Any

from tools.device.hwtest import audio, screen
from tools.device.hwtest.panel import Panel, PanelError
from tools.device.hwtest.target import Target

SILENT = 0.003  # peak of a capture with nothing playing
XFADE_ROW = 7  # the first dynamic machine in the DT2 machine list, after the stock rows (finding 33)
PLAY = {"REV": 0, "REV.L": 256, "FWD.L": 512, "FWD": 768}  # XFADE word PLAY (raw)


class Fail(AssertionError):
    pass


class Scene:
    def __init__(self, t: Target, p: Panel, out: Path):
        self.t, self.p, self.out = t, p, out
        self._cap_t0 = 0.0
        self._cap_path = out / "capture.wav"
        self.restored: list[str] = []  # the knobs `restore` found changed and put back
        self.used: set[int] = (
            set()
        )  # the patterns the run selected (and so may have changed)
        self.rate = 1.0  # capture seconds per clock second (the emulator's instruction clock is not exactly its audio clock)

    # -- transport and navigation
    def stop(self) -> None:
        self.p.tap("STOP", after_ms=60)
        self.p.tap("STOP", after_ms=200)

    def home(self) -> None:
        self.p.taps("NO", 3, after_ms=120)

    def pattern(self, n: int) -> None:
        """Pick pattern N of the bank (stopped: at once)."""
        self.p.log.poll()
        keep = {k: list(v) for k, v in self.p.touched.items()}
        self.p.combo("PTN", f"TRIG {n}", after_ms=300)
        self.p.tap("NO", after_ms=150)
        self.p.forget(keep)
        self.p.pattern = n
        self.used.add(n)

    def revert(self, n: int) -> None:
        """FUNC + NO on pattern N: its sequence, kit (every knob) and tempo come back from the temp area."""
        self.pattern(n)
        self.p.combo("FUNC", "NO", after_ms=500)
        self.p.forget({k: v for k, v in self.p.touched.items() if k[0] != n})

    def restore(self) -> None:
        """Put back every pattern the run selected (the teardown: also after a failure or a time-out); ends on A01."""
        self.stop()
        self.home()
        self.p.log.poll()
        self.restored = self.p.dirty()
        for n in sorted(self.used, reverse=True):
            self.revert(n)
        self.pattern(1)

    PAGES = ("SRC", "FLTR", "AMP", "FX")

    def fingerprint(self) -> dict[str, Any]:
        """What the project's parameters look like now, for the run's self-check: per pattern A01, A02 and track 1, 2 the screen of both
        pages of FLTR, AMP and FX and page 1 of SRC (the knob values as drawn), and on the emulator every Sound word of the 16 tracks."""
        out: dict[str, Any] = {}
        self.stop()
        for n in (2, 1):
            self.home()
            self.pattern(n)
            words = self.t.sound_words()
            if words is not None:
                out[f"A{n:02d} words"] = words
            for trk in (1, 2):
                self.track(trk)
                self.p.tap(
                    "TRIG", after_ms=350
                )  # another page first: each key below then opens its page 1
                for key in self.PAGES:
                    for page in (
                        (1, 2) if key != "SRC" else (1,)
                    ):  # SRC page 2 is a live view (XFADE's waveform and playhead)
                        self.p.tap(key, after_ms=350)
                        out[f"A{n:02d} track {trk} {key} page {page}"] = (
                            screen.region_hash(
                                self.p.shot(), 0, 11, 128, 64
                            )  # below the title bar (the tempo is not a parameter of a track)
                        )
            self.track(1)
        self.home()
        return out

    def track(self, n: int) -> None:
        self.p.log.poll()
        self.p.combo("TRK", f"TRIG {n}", after_ms=250)

    def trigs(self, steps: list[int]) -> None:
        """Grid recording: put trigs on STEPS (1 to 16) of the active track (the sequence was cleared, so each tap adds one)."""
        self.p.tap("RECORD", after_ms=200)
        for s in steps:
            self.p.tap(f"TRIG {s}", after_ms=60)
        self.p.tap("RECORD", after_ms=200)

    def reset_pattern(self, n: int = 1) -> None:
        self.stop()
        self.home()
        self.revert(n)  # from the temp area
        for _ in range(2):
            self.p.combo(
                "FUNC", "PLAY", after_ms=500
            )  # clear the sequence (a second clear in a row would undo it: checked below)
            x = self.play("reset", 700)
            if audio.peak(audio.mono(x)) < SILENT:
                return
        raise Fail(
            f"pattern A{n:02d} is not silent after clearing its sequence (peak {audio.peak(audio.mono(x)):.3f})"
        )

    def src_page(self, page: int) -> None:
        """Open page PAGE (1 or 2) of the active track's SRC: from another page SRC opens on page 1, SRC again turns to page 2. On XFADE the
        page is checked against its mark."""
        self.home()
        self.p.tap("FLTR", after_ms=300)
        self.p.tap("SRC", after_ms=400)
        if page == 2:
            self.p.tap("SRC", after_ms=400)
        self.p.wait(100)
        self.p.mark(f"xfade.p{page}", "labels")

    def stock_page(self) -> None:
        """Page 1 of SRC on a track of any machine (no mark: a stock machine's page)."""
        self.home()
        self.p.tap("FLTR", after_ms=300)
        self.p.tap("SRC", after_ms=400)

    # -- captures
    def capture_start(self, name: str) -> None:
        self._cap_path = self.out / f"{name}.wav"
        self.t.capture_start(self._cap_path)
        self._cap_t0 = self.t.now_ms()

    def at(self) -> float:
        """Seconds since the running capture started (the time of an input in the capture)."""
        return (self.t.now_ms() - self._cap_t0) / 1000 * self.rate

    def capture_stop(self) -> Any:
        span = (self.t.now_ms() - self._cap_t0) / 1000
        x = self.t.capture_stop()
        if span > 1.0 and len(x):
            self.rate = len(x) / audio.RATE / span
        return x

    def capture(self, name: str, during: Callable[[], None], tail_ms: float = 0) -> Any:
        self.capture_start(name)
        try:
            during()
            if tail_ms:
                self.p.wait(tail_ms)
        finally:
            x = self.capture_stop()
        return x

    def play(
        self, name: str, play_ms: float, stops: int = 2, tail_ms: float = 300
    ) -> Any:
        """PLAY for PLAY_MS, STOP STOPS times, capture all of it."""

        def run() -> None:
            self.p.tap("PLAY", hold_ms=40, after_ms=play_ms)
            for _ in range(stops):
                self.p.tap("STOP", hold_ms=40, after_ms=60)

        return self.capture(name, run, tail_ms)

    def note_capture(
        self,
        name: str,
        notes: list[tuple[int, int, int]],
        hold_ms: float,
        tail_ms: float = 400,
    ) -> Any:
        """Hold NOTES ((channel, note, velocity)) for HOLD_MS, release, capture."""

        def run() -> None:
            for ch, n, v in notes:
                self.p.note(ch, n, v)
            self.p.wait(hold_ms)
            for ch, n, _ in notes:
                self.p.off(ch, n)

        return self.capture(name, run, tail_ms)

    def screenshot(self, name: str) -> bytes:
        from tools.control.digi_client import oled_png

        f = self.p.shot()
        (self.out / f"{name}.png").write_bytes(oled_png(f, 2))
        return f


def emu_prep(s: Scene) -> None:
    """The emulator only: make the hardware precondition of README.md (track 1 XFADE with the test sample assigned to its stock SAMP slot), then save the pattern to the
    temp area (FUNC + YES), which `reset_pattern` reloads. On the device the user prepares and loads the scratch project instead."""
    p = s.p
    s.stop()
    s.home()
    s.pattern(1)
    s.track(1)
    p.combo("FUNC", "SRC", after_ms=400)  # the machine list
    p.taps("UP", 16, after_ms=50)
    p.taps("DOWN", XFADE_ROW, after_ms=50)
    p.tap("YES", after_ms=300)
    p.tap("YES", after_ms=600)
    s.src_page(1)
    p.turn(
        "D", 4, after_ms=500
    )  # a turn of D opens the stock sample list (knob D is the stock SAMP)
    p.combo(
        "FUNC", "YES", after_ms=1500
    )  # ASSIGN SAMPLE: the +Drive browser for the track's slot
    p.taps("UP", 12, after_ms=60)
    p.tap(
        "DOWN", after_ms=150
    )  # `Factory`, then the test sample (it sorts first among the card's files)
    p.tap("YES", after_ms=2500)
    s.home()
    p.combo("FUNC", "YES", after_ms=500)  # save the pattern to the temp area
    x = s.note_capture("emu-prep", [(0, 60, 100)], 800)
    f = audio.pitch(audio.seg(x, 0.4, 0.8))
    if not 200 < f < 240:
        raise PanelError(
            f"emulator prep: track 1 does not play the test sample (pitch {f:.0f} Hz)"
        )
