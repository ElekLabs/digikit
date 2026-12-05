"""SETTINGS > DIGIKIT, driven like a user does it: DIRECT JUMP, TUNE SNAP, VOICES, PARA and ANALOG per track, read back from the settings record.

`Digikit` reads the keys at the start (`start`), every setter checks the screen marks before YES and checks the record after the change,
and `restore` puts back every value the run changed (an unset key comes back as its explicit default: TUNE SNAP OCT, VOICES 1, PARA OFF,
ANALOG 0). VOICES is 0 for DYN or the voices a track reserves (16 in all at most: the menu's list stops at 16 less the other tracks').
"""

from __future__ import annotations

from typing import Any

from tools.device.hwtest.panel import Panel, PanelError

# rows of the DIGIKIT page (no safe-mode notice: the suite refuses a device in safe mode)
ROWS = {
    "about": 0,
    "health": 1,
    "memory": 2,
    "modules": 3,
    "jump": 4,
    "snap": 5,
    "voices": 6,
    "para": 7,
    "analog": 8,
}
DYN = 0  # VOICES DYN
PARA_MODES = [
    "OFF",
    "ON",
]  # the menu offers OFF and ON (TIME); a saved 2..4 (archived modes) loads as ON


class Digikit:
    def __init__(self, p: Panel):
        self.p = p
        self.start = self.read()
        self.touched: set[str] = set()

    def read(self) -> dict[str, Any]:
        s = self.p.settings()
        jump = s.get("seq/direct_jump")
        snap = s.get("seq/tune_snap")
        res = s.get("voice/reserve")
        voices = (
            Panel.u8x16(res, 1)
            if res and len(res) == 16
            else [
                DYN if 2 <= v <= 16 else 1 for v in Panel.u8x16(s.get("voice/count"), 1)
            ]
        )  # the old key's counts 2..16 load as DYN
        return {
            "jump": bool(jump and jump[0] == 1),
            "snap": bool(snap and snap[0] == 1),
            "voices": voices,
            "para": Panel.u8x16(s.get("voice/para"), 0),
            "analog": Panel.u8x16(s.get("voice/analog"), 0),
        }

    # -- navigation
    def open(self) -> None:
        p = self.p
        p.taps("NO", 4, after_ms=120)
        p.tap("SETTINGS", after_ms=700)
        p.taps("DOWN", 24, after_ms=40)  # DIGIKIT is the last row of SETTINGS
        p.wait(150)
        p.mark("settings.digikit")
        p.tap("YES", after_ms=700)
        p.mark("digikit", "title")

    def close(self) -> None:
        self.p.taps("NO", 4, after_ms=150)

    def goto(self, name: str) -> None:
        p = self.p
        if name == "snap":
            # TUNE SNAP is the row after DIRECT JUMP; its text shows the value (OCT or SEMI), so it has no fixed mark. The pop-up's mark
            # (snap.choice) guards the YES that changes it.
            self.goto("jump")
            p.tap("DOWN", after_ms=150)
            return
        p.taps("UP", 10, after_ms=40)
        if p.learn is not None:
            p.taps("DOWN", ROWS[name], after_ms=60)
            p.wait(150)
            p.mark(f"digikit.{name}")
            return
        for _ in range(len(ROWS) + 2):
            p.wait(120)
            if p.is_mark(f"digikit.{name}"):
                return
            p.tap("DOWN", after_ms=60)
        raise PanelError(f"DIGIKIT row {name} not found")

    def tour(self) -> None:
        """Open every DIGIKIT settings page, the PARA and TUNE SNAP pop-ups and the VOICES and ANALOG VOICES value lists, change nothing, and keep a PNG of each in the run
        folder (screen-*.png). A pop-up that overflows the stock window faults the device (core/ui MAX_CHOICE), which stops the run here."""
        p = self.p
        self.open()
        for name in ("voices", "para", "analog"):
            self.goto(name)
            p.tap("YES", after_ms=600)
            p.mark(name, "title")
            p.snap(f"screen-{name}")
            if name == "para":
                p.tap(
                    "YES", after_ms=500
                )  # the pop-up of the highlighted track; NO leaves it unchanged
                p.mark("para.choice", "dialog")
                p.snap("screen-para-popup")
                p.tap("NO", after_ms=400)
            if name == "voices":
                p.tap(
                    "YES", after_ms=600
                )  # the value list of the highlighted track; only YES on a value changes it
                p.mark("voices.list", "list")
                p.snap("screen-voices-list")
                p.tap("NO", after_ms=400)
            p.tap("NO", after_ms=400)
        self.goto("snap")
        p.tap("YES", after_ms=500)  # the TUNE SNAP pop-up; NO leaves it unchanged
        p.mark("snap.choice", "dialog")
        p.snap("screen-snap-popup")
        p.tap("NO", after_ms=400)
        self.goto("analog")
        p.tap("DOWN", after_ms=150)  # ANALOG VOICES, the row after ANALOG
        p.tap("YES", after_ms=600)
        p.snap("screen-analog-voices")
        p.tap(
            "YES", after_ms=600
        )  # the value list of the highlighted track; only YES on a value changes it
        p.snap("screen-analog-voices-list")
        p.taps("DOWN", 9, after_ms=60)
        p.wait(150)
        p.snap("screen-analog-voices-list-end")
        p.tap("NO", after_ms=400)
        p.tap("NO", after_ms=400)
        self.close()

    def _submenu(self, name: str, row: int) -> None:
        """Open VOICES, PARA or ANALOG and highlight ROW (0 the first)."""
        self.goto(name)
        self.p.tap("YES", after_ms=600)
        self.p.mark(name, "title")
        self.p.taps("UP", 18, after_ms=40)
        self.p.taps("DOWN", row, after_ms=60)
        self.p.wait(150)

    # -- setters (each checks the record)
    def set_jump(self, on: bool) -> None:
        if self.read()["jump"] == on and self.p.learn is None:
            return
        self.touched.add("jump")
        self.open()
        self.goto("jump")
        self.p.tap("YES", after_ms=300)
        self.close()
        if self.read()["jump"] != on and self.p.learn is None:
            raise PanelError(f"DIRECT JUMP did not change to {on}")

    def _value(self, name: str, row: int, index: int, value: int) -> None:
        cur = self.read()[name][index]
        if cur == value and self.p.learn is None:
            return
        self.touched.add(name)
        self.open()
        self._submenu(name, row)
        d = value - cur
        self.p.taps("RIGHT" if d > 0 else "LEFT", abs(d), after_ms=30)
        self.p.wait(200)
        self.close()
        got = self.read()[name]
        want = [value] * 16 if (name == "analog" and row == 0) else None
        if self.p.learn is None and (got[index] != value or (want and got != want)):
            raise PanelError(f"{name} row {row}: {got[index]}, wanted {value}")

    def set_snap(self, semi: bool) -> None:
        """TUNE SNAP: OCT (False) or SEMI (True), from its pop-up (OCT, SEMI)."""
        if self.read()["snap"] == semi and self.p.learn is None:
            return
        self.touched.add("snap")
        self.open()
        self.goto("snap")
        self.p.tap("YES", after_ms=500)
        self.p.mark("snap.choice", "dialog")
        self.p.taps("UP", 3, after_ms=40)
        self.p.taps("DOWN", int(semi), after_ms=60)
        self.p.tap("YES", after_ms=400)
        self.close()
        if self.p.learn is None and self.read()["snap"] != semi:
            raise PanelError(f"TUNE SNAP did not change to {'SEMI' if semi else 'OCT'}")

    def set_voices(self, track: int, n: int) -> None:
        """VOICES of TRACK: DYN (0) or 1..16 reserved. The value list opens on the current value (row 1 is DYN); the caller frees voices first
        (other tracks to DYN) when the reservations would pass 16: the list ends at the most the track may take."""
        now = self.read()["voices"]
        cur = now[track - 1]
        if cur == n and self.p.learn is None:
            return
        most = 16 - sum(v for i, v in enumerate(now) if i != track - 1)
        if n > most:
            raise PanelError(
                f"VOICES track {track}: {n} is over the {most} the other tracks leave"
            )
        self.touched.add("voices")
        self.open()
        self._submenu("voices", track - 1)
        self.p.tap("YES", after_ms=600)  # the value list, on the current value
        self.p.mark("voices.list", "list")
        d = n - cur
        self.p.taps("DOWN" if d > 0 else "UP", abs(d), after_ms=60)
        self.p.wait(150)
        self.p.tap("YES", after_ms=400)
        self.close()
        got = self.read()["voices"]
        if self.p.learn is None and got[track - 1] != n:
            raise PanelError(f"VOICES track {track}: {got[track - 1]}, wanted {n}")

    def reserve(self, want: dict[int, int]) -> None:
        """Give the tracks of WANT (track: DYN or 1..16) their VOICES; tracks 16, 15, ... not in WANT go to DYN until the reservations fit."""
        now = self.read()["voices"]
        for t, n in sorted(want.items(), key=lambda kv: kv[1]):
            if n <= now[t - 1]:
                self.set_voices(t, n)
        now = self.read()["voices"]
        need = sum(n for n in want.values()) + sum(
            v for i, v in enumerate(now) if i + 1 not in want
        )
        for t in range(16, 0, -1):
            if need <= 16:
                break
            if t not in want and now[t - 1] > 0:
                need -= now[t - 1]
                self.set_voices(t, DYN)
        for t, n in sorted(want.items(), key=lambda kv: kv[1]):
            self.set_voices(t, n)

    def set_analog(self, track: int, v: int) -> None:
        """ANALOG of TRACK (1 to 16; the ALL row is not used: it steps from its own value, not the tracks')."""
        self._value("analog", track, track - 1, v)

    def set_para(self, track: int, mode: int) -> None:
        if self.read()["para"][track - 1] == mode and self.p.learn is None:
            return
        self.touched.add("para")
        self.open()
        self._submenu("para", track - 1)
        self.p.tap("YES", after_ms=500)  # the mode choice
        self.p.mark("para.choice", "dialog")
        self.p.taps("UP", 6, after_ms=40)
        self.p.taps("DOWN", mode, after_ms=60)
        self.p.tap("YES", after_ms=400)
        self.close()
        if self.p.learn is None and self.read()["para"][track - 1] != mode:
            raise PanelError(f"PARA track {track} did not change to {PARA_MODES[mode]}")

    def restore(self) -> list[str]:
        """Put back what the run changed; returns what still differs (empty when all is back)."""
        s = self.start
        now = self.read()
        if "jump" in self.touched and now["jump"] != s["jump"]:
            self.set_jump(s["jump"])
        if "snap" in self.touched and now["snap"] != s["snap"]:
            self.set_snap(s["snap"])
        # VOICES: the lower values first, so each larger one fits next to the others
        for t in sorted(range(16), key=lambda t: s["voices"][t]):
            if self.read()["voices"][t] > s["voices"][t]:
                self.set_voices(t + 1, s["voices"][t])
        for t in range(16):
            if self.read()["voices"][t] != s["voices"][t]:
                self.set_voices(t + 1, s["voices"][t])
        for t in range(16):
            if min(now["para"][t], 1) != min(s["para"][t], 1):
                self.set_para(t + 1, min(s["para"][t], 1))
        now = self.read()
        for t in range(
            16
        ):  # per track: the ALL row moves from its own value, which may already be the target
            if now["analog"][t] != s["analog"][t]:
                self.set_analog(t + 1, s["analog"][t])
        end = self.read()
        return [
            k for k in ("jump", "snap", "voices", "para", "analog") if end[k] != s[k]
        ]
