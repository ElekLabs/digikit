"""The device's own reports during a run: the digikit/debug log (read incrementally) and what it says about health.

`Log.poll` reads the events since the last poll and hands each to the listeners. `Health` is one listener: it keeps the last HEALTH event
(cpu_pct, dsp_avg_pct, dsp_max_pct), counts the fault kinds and compares the guard's fault counters of MODULES with the start of the run.
`anomalies()` lists what must stop the run.
"""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

from tools.device import dklog as L

FAULT_KINDS = {
    "FAULT_FOUND",
    "CRASH_FOUND",
    "SAFE",
    "DSP_STOPPED",
    "DSP_ABSENT",
    "FX_FAULT",
    "FX_DISABLED",
    "MACHINE_FAULT",
    "MACHINE_DISABLED",
    "TABLE_BAD",
    "POOL_LOST",
}
# A HEALTH event beyond these stops the run (the emulator measured 43 % with 32 XFADE notes, 67 % with 32 stock notes)
DSP_MAX_ABORT_PCT = 95.0
CPU_ABORT_PCT = 95.0


class DeviceRestarted(RuntimeError):
    pass


def signed(v: int) -> int:
    return v - (1 << 32) if v >= 1 << 31 else v


class Log:
    def __init__(self, up: Any):
        self.up = up
        _, newest, _ = up.log_page(0)
        self.next = newest + 1 if newest else 0
        self.listeners: list[Callable[[dict[str, Any]], None]] = []
        self.kept: list[
            dict[str, Any]
        ] = []  # every event of the run, for the run folder

    def poll(self) -> list[dict[str, Any]]:
        out: list[dict[str, Any]] = []
        while True:
            _, newest, evs = self.up.log_page(self.next)
            if newest and newest + 1 < self.next:
                raise DeviceRestarted(
                    f"the log starts again (was at {self.next}, now {newest}): the device restarted"
                )
            if not evs:
                return out
            for e in evs:
                d = L.event_dict(e)
                out.append(d)
                self.kept.append(d)
                for f in self.listeners:
                    f(d)
            self.next = evs[-1][0] + 1
            if self.next > newest:
                return out


class Health:
    def __init__(self, up: Any, log: Log):
        self.up = up
        self.last: dict[str, Any] | None = None
        self.dsp_max_seen = 0.0
        self.faults: list[str] = []
        self.start = self._counters()
        log.listeners.append(self.feed)

    def _counters(self) -> dict[str, tuple[int, bool]]:
        return {
            m["name"]: (int(m.get("faults") or 0), bool(m.get("guard_off")))
            for m in self.up.modules()["modules"]
        }

    def feed(self, d: dict[str, Any]) -> None:
        if d["kind"] == "HEALTH":
            self.last = d["fields"]
            self.dsp_max_seen = max(
                self.dsp_max_seen, self.last.get("dsp_max_pct") or 0.0
            )
        elif d["kind"] in FAULT_KINDS:
            self.faults.append(L.text_of(d).strip())

    def counters(self) -> dict[str, tuple[int, bool]]:
        return self._counters()

    def anomalies(self) -> list[str]:
        """What stops the run: a fault event, a guard counter above the start, a guard switched off, a HEALTH reading past the limits, safe mode, a crash."""
        out = list(self.faults)
        now = self._counters()
        for name, (n, off) in now.items():
            n0, off0 = self.start.get(name, (0, False))
            if n > n0:
                out.append(f"{name}: guard faults {n0} -> {n}")
            if off and not off0:
                out.append(f"{name}: the guard switched it off")
        info = self.up.info()
        if info.get("safe"):
            out.append("the device is in safe mode")
        if info.get("crash_found"):
            out.append("INFO reports a crash record")
        h = self.last or {}
        if (h.get("dsp_max_pct") or 0) > DSP_MAX_ABORT_PCT:
            out.append(f"HEALTH dsp_max_pct {h['dsp_max_pct']} > {DSP_MAX_ABORT_PCT}")
        if (h.get("cpu_pct") or 0) > CPU_ABORT_PCT:
            out.append(f"HEALTH cpu_pct {h['cpu_pct']} > {CPU_ABORT_PCT}")
        return out

    def summary(self) -> dict[str, Any]:
        return {
            "last": self.last,
            "dsp_max_seen": self.dsp_max_seen,
            "faults": self.faults,
            "counters": self._counters(),
        }
