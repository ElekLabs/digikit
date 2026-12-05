"""SETTINGS > DIGIKIT, driven like a user does it: DIRECT JUMP, VOICES, PARA and ANALOG per track, read back from the settings record.

`Digikit` reads the four keys at the start (`start`), every setter checks the screen marks before YES and checks the record after the change,
and `restore` puts back every value the run changed (an unset key comes back as its explicit default: VOICES 1, PARA OFF, ANALOG 0).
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
    "voices": 5,
    "para": 6,
    "analog": 7,
}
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
        return {
            "jump": bool(jump and jump[0] == 1),
            "voices": Panel.u8x16(s.get("voice/count"), 1),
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
        """Open every DIGIKIT settings page, the PARA pop-up and the ANALOG VOICES value list, change nothing, and keep a PNG of each in the run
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

    def set_voices(self, track: int, n: int) -> None:
        self._value("voices", track - 1, track - 1, n)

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
        for t in range(16):
            if now["voices"][t] != s["voices"][t]:
                self.set_voices(t + 1, s["voices"][t])
            if min(now["para"][t], 1) != min(s["para"][t], 1):
                self.set_para(t + 1, min(s["para"][t], 1))
        now = self.read()
        for t in range(
            16
        ):  # per track: the ALL row moves from its own value, which may already be the target
            if now["analog"][t] != s["analog"][t]:
                self.set_analog(t + 1, s["analog"][t])
        end = self.read()
        return [k for k in ("jump", "voices", "para", "analog") if end[k] != s[k]]
