"""Hands on the device: panel keys and encoders through digikit/remote, MIDI notes, screenshots and screen marks, at a bounded rate.

Every input waits at least `MIN_GAP_MS` after the last one, so the UI is never flooded. Keys go by their label in the device's LED file
(`devices/digitakt-ii-leds.toml`). `knob` sets a Sound parameter word in a closed loop on the debug log's PARAM_CHANGE events (log level debug).
"""

from __future__ import annotations

import struct
from typing import Any

from tools.device import devprobe, dkproto
from tools.device.hwtest import screen
from tools.device.hwtest.health import Log, signed
from tools.device.hwtest.target import Target

MIN_GAP_MS = 40  # between two remote inputs
DESCENT_MAX = 12  # turns of -128 at most on the way to a knob's bottom
TURN_GAP_MS = 30  # between the parts of a turn larger than the module's turn limit
ENCODERS = {c: i + 1 for i, c in enumerate("ABCDEFGH")} | {"LEVEL": 9}


class PanelError(RuntimeError):
    """The UI is not where the suite expects it; the key was not pressed."""


class Panel:
    def __init__(self, target: Target, log: Log, device: str = "dt2"):
        self.t = target
        self.up = target.uploader()
        self.log = log
        self.keys = devprobe.load_key_map(device)
        self.marks = screen.load_marks()
        self.learn: dict[str, str] | None = (
            None  # set by --learn-marks: record marks instead of checking them
        )
        self.turn_limit = self.up.remote_state()["turn_limit"] or 30
        self._last = -1e9
        self.held: set[str] = set()
        self.dump_dir: Any = (
            None  # a folder: a frame that fails a mark is written there
        )
        self.notes: set[tuple[int, int]] = set()
        # every Sound word a turn moved, read from PARAM_CHANGE: (pattern, track, word index) -> [the value before the run's first
        # change, the value now]. `Scene` sets `pattern` and forgets a pattern's entries when it reloads the pattern.
        self.pattern = 1
        self.touched: dict[tuple[int, int, int], list[int]] = {}
        self._params: list[tuple[int, int, int, int]] = []
        log.listeners.append(self._param_change)

    def _param_change(self, d: dict[str, Any]) -> None:
        f = d["fields"]
        if d["kind"] != "PARAM_CHANGE" or f["index"] >= 0x1000:
            return
        self._params.append(
            (f["track"], f["index"], signed(f["old"]), signed(f["new"]))
        )
        self.touched.setdefault(
            (self.pattern, f["track"], f["index"]), [signed(f["old"]), 0]
        )[1] = signed(f["new"])

    def forget(self, keep: dict[tuple[int, int, int], list[int]]) -> None:
        """Drop the PARAM_CHANGE events of a pattern change or reload (the selected track's words become another kit's, no knob moved):
        `touched` is KEEP again."""
        self.log.poll()
        self._params = []
        self.touched = keep

    def dirty(self) -> list[str]:
        """The Sound words that are not at the value they had before the run's first change of them."""
        return [
            f"A{pt:02d} track {t + 1} word {i}: {a} -> {b}"
            for (pt, t, i), (a, b) in sorted(self.touched.items())
            if a != b
        ]

    # -- pacing
    def wait(self, ms: float) -> None:
        self.t.sleep_ms(ms)

    def _gap(self, ms: float = MIN_GAP_MS) -> None:
        left = self._last + ms - self.t.now_ms()
        if left > 0:
            self.t.sleep_ms(left)
        self._last = self.t.now_ms()

    # -- keys
    def code(self, label: str) -> int:
        k = label.replace(" ", "").lower()
        if k not in self.keys:
            raise KeyError(f"no key {label!r}")
        return self.keys[k]

    def key(self, label: str, down: bool) -> None:
        self._gap()
        self.up.remote_key(self.code(label), down)
        (self.held.add if down else self.held.discard)(label)

    def tap(self, label: str, hold_ms: float = 60, after_ms: float = 150) -> None:
        self.key(label, True)
        self.t.sleep_ms(hold_ms)
        self.key(label, False)
        self.t.sleep_ms(after_ms)

    def taps(
        self, label: str, n: int, after_ms: float = 80, hold_ms: float = 40
    ) -> None:
        for _ in range(n):
            self.tap(label, hold_ms=hold_ms, after_ms=after_ms)

    def combo(self, hold: str, label: str, after_ms: float = 250) -> None:
        """Hold HOLD, tap LABEL, let go of HOLD (FUNC + NO, TRK + TRIG 2, PTN + TRIG 1 ...)."""
        self.key(hold, True)
        try:
            self.t.sleep_ms(30)
            self.tap(label, after_ms=30)
        finally:
            self.key(hold, False)
        self.t.sleep_ms(after_ms)

    def release_all(self) -> None:
        self.up.remote_release()
        self.held.clear()

    # -- encoders
    def turn(self, enc: str | int, counts: int, after_ms: float = 120) -> int:
        """Turn an encoder by COUNTS (4 counts are one detent); returns the counts the module took."""
        e = ENCODERS[enc] if isinstance(enc, str) else enc
        left, took = counts, 0
        while left:
            part = max(-self.turn_limit, min(self.turn_limit, left))
            self._gap(TURN_GAP_MS)
            st, b = self.up.request(
                dkproto.SERVICE_CMD["REMOTE_TURN"], bytes((e, part & 0xFF))
            )
            if st != 0:
                raise PanelError(f"remote turn refused ({st})")
            n = b[0] - 256 if b[0] > 127 else b[0]
            if n == 0:
                break
            took += n
            left -= n
        self.t.sleep_ms(after_ms)
        self.log.poll()  # the change goes into `touched` before another track or a reload takes the watch's snapshot again
        return took

    def watch(self) -> None:
        """(Re)start the debug module's Sound watch: it takes a new snapshot when the log level is raised (a kit reload leaves it silent)."""
        self.up.logcfg(3)
        self.up.logcfg(4)
        self.t.sleep_ms(100)
        self.log.poll()
        self._params = []

    def param_events(self, track: int | None = 0) -> list[tuple[int, int]]:
        """(word index, new value) of the PARAM_CHANGE events since the last poll, of TRACK (0 is track 1; None: any)."""
        return [
            (i, new)
            for t, i, _, new in self.param_changes()
            if track is None or t == track
        ]

    def param_changes(self) -> list[tuple[int, int, int, int]]:
        """(track, word index, old, new) of the PARAM_CHANGE events since the last call."""
        self.log.poll()
        got, self._params = self._params, []
        return got

    def knob(
        self, enc: str, target: int, tol: int = 0, unit: int = 256, track: int = 0
    ) -> int:
        """Turn ENC until the Sound word it moves is TARGET (raw, within TOL), read back from PARAM_CHANGE. Returns the value.
        The firmware's encoder filter keeps counts back and speeds up a fast turn, so the knob goes to the bottom of its range first, then up in
        turns that shrink near the target, with a read-back after each."""
        self.watch()
        index: int | None = None
        cur = 0
        # Down until two turns in a row move nothing: the bottom. A fixed number of turns is not enough: the encoder filter swallows the first
        # counts of an idle knob, and the stock decoder drops every delta for 0x27 ticks after its clock wraps (0x4011e5d0: now - last <= 0x27
        # with last 0), so a knob left at its top could keep it and then never move on the way up (no PARAM_CHANGE: "stuck at 0").
        quiet = 0
        for _ in range(DESCENT_MAX):
            self.turn(enc, -128)
            got = self.param_events(track)
            if got:
                index, cur = got[-1]
                quiet = 0
            else:
                quiet += 1
                if quiet >= 2:
                    break
        stall = 0
        for _ in range(200):
            d = (
                target - cur if index is not None else unit * 8
            )  # unknown: at the bottom, go up until it moves
            if index is not None and abs(d) <= tol:
                return cur
            n = round(abs(d) / unit)
            mag = 4 if n <= 4 else min(64, 2 * n)
            self.turn(enc, mag if d > 0 else -mag, after_ms=150)
            got = [
                (i, v)
                for i, v in self.param_events(track)
                if index is None or i == index
            ]
            if got:
                stall = 0
                index, cur = got[-1]
            else:
                stall += 1
                if stall > 16:
                    raise PanelError(f"knob {enc}: stuck at {cur}, wanted {target}")
        raise PanelError(f"knob {enc}: did not reach {target} (at {cur})")

    # -- MIDI
    def note(self, ch: int, n: int, vel: int = 100) -> None:
        self.t.send(bytes((0x90 | ch, n, vel)))
        self.notes.add((ch, n))

    def off(self, ch: int, n: int) -> None:
        self.t.send(bytes((0x80 | ch, n, 0)))
        self.notes.discard((ch, n))

    def all_off(self) -> None:
        for ch, n in sorted(self.notes):
            self.t.send(bytes((0x80 | ch, n, 0)))
        self.notes.clear()
        for ch in range(16):
            self.t.send(bytes((0xB0 | ch, 123, 0)))
            self.t.send(bytes((0xB0 | ch, 120, 0)))

    # -- the screen
    def shot(self) -> bytes:
        return self.t.screenshot()

    def mark(self, name: str, kind: str = "row") -> bytes:
        """Check that the screen shows mark NAME (kind: row, title, bar, labels); raises PanelError, so no key is pressed in the wrong place."""
        f = self.shot()
        have = {
            "row": screen.row,
            "title": screen.title,
            "bar": screen.bar,
            "list": screen.list_title,
            "labels": screen.labels,
            "dialog": screen.dialog,
        }[kind](f)
        if self.learn is not None:
            if have is None:
                self._dump(name, f)
                raise PanelError(f"learning {name}: nothing highlighted")
            self.learn[name] = have
            return f
        want = self.marks.get(name)
        if want is None:
            raise PanelError(
                f"no mark {name!r} in marks.json: run the suite with --emu --learn-marks"
            )
        if have != want:
            self._dump(name, f)
            raise PanelError(
                f"the screen is not at {name} ({kind} {have}, expected {want})"
            )
        return f

    def snap(self, name: str) -> None:
        """A PNG of the screen as NAME.png in the run folder (when there is one)."""
        if self.dump_dir is not None:
            from tools.control.digi_client import oled_png

            (self.dump_dir / f"{name}.png").write_bytes(oled_png(self.shot(), 2))

    def _dump(self, name: str, f: bytes) -> None:
        if self.dump_dir is not None:
            from tools.control.digi_client import oled_png

            (self.dump_dir / f"mark-{name}.png").write_bytes(oled_png(f, 2))

    def is_mark(self, name: str, kind: str = "row") -> bool:
        f = self.shot()
        have = {
            "row": screen.row,
            "title": screen.title,
            "bar": screen.bar,
            "list": screen.list_title,
            "labels": screen.labels,
            "dialog": screen.dialog,
        }[kind](f)
        return self.learn is None and have == self.marks.get(name)

    # -- the settings record
    def settings(self) -> dict[str, bytes]:
        from tools.device import dksettings

        rec = dksettings.decode(self.up.settings_record()[3])
        return {k.decode(): v for k, v in rec.entries} if rec else {}

    def logcfg(self, default: int | None = None) -> dict[str, Any]:
        return self.up.logcfg(default)

    @staticmethod
    def u8x16(v: bytes | None, unset: int) -> list[int]:
        return list(v) if v and len(v) == 16 else [unset] * 16

    @staticmethod
    def pack(v: list[int]) -> bytes:
        return struct.pack("16B", *v)
