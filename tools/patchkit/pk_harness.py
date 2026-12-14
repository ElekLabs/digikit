#!/usr/bin/env python3
"""patchkit smoke harness: drive a (patched) firmware in the control daemon and judge it.

    uv run python -m tools.patchkit.pk_harness run [--matrix FILE] [--cell DEV-FW:mod,mod ...] [--update]
                                          [--tests smoke|quick|all] [--seed N] [--stress-actions N]
    uv run python -m tools.patchkit.pk_harness list                 # the cells of the matrix
    mise run patch:test [-- --matrix FILE]

A *cell* is device x firmware x module set (matrix TOML `[[cell]]`: `device`, `firmware`, `modules`, optional
`stall_ms`). For each cell the harness builds the patched image (`tools/patchkit/patchkit.py patch`; stock when the set is
empty), spawns a daemon on the stock firmware's ready inputs, loads the image (`firmware.load`, DSP-only changes hot,
a MAIN change by the cached coupled cold boot), and runs *tours*: `tests/patchkit/smoke/tours/smoke.toml` (boot to the
readiness contract, track and pattern change, audition, play/stop with the sequencer running, machine menu open and
close, save project and reload, a seeded random-input stress) and the tests of the modules in the set
(`modules/**/tests/*.toml`). Every segment starts from `restart`, so segments do not depend on each other.

After every input and every segment the harness asserts: no `fault` (status.cf.error, GUEST_FAULT), no DSP halt, no
main-loop stall (status.heartbeat, the controller's `stall` events), and its own checks: `expect_frame` against the
golden SHA-256 (tests/patchkit/smoke/goldens.json, keyed `DEV-FW/<module set>/<segment>/<checkpoint>`; **only hashes are
committed**, the PNGs go to out/runs/patchkit/frames/), `expect_pcm_db` over the PCM tap's 100 ms windows.

Step format (TOML `[[segment.step]]` / `[[step]]`, exactly one action key each; names are the key labels and aliases of
`devices/<stem>-leds.toml`, case-insensitive; numbers are raw codes):

    tap = "TRIG 1"                 press and release (hold_ms, default 20)
    tap = ["TRK", "TRIG 2"]        chord: the first key is held while the others are tapped
    hold = "PLAY"  ms = 500        press, run ms, release
    turn = "ENC A"  by = 2         encoder rotation (ENC A..H, LEVEL); negative = left; `events = 30` sends a burst of
                                   30 events 2 ms apart (the encoder accelerates by event spacing: one slow event
                                   moves a value by about nothing)
    wait_ms = 300                  run that many emulated milliseconds
    expect_frame = "name"          hash of the OLED frame against the golden (PNG to out/); `differs_from = "other"`
                                   `within_ms = 3000` polls emulated time until the firmware shows the golden (a bound against a hang,
                                   not a wait: the boot's project load and the save end by themselves)
    expect_pcm_db = {min = -60, max = -3}   peak 100 ms-window RMS (dBFS) since the last input started
    expect_no_fault = true         assert the health now (it is also asserted after every input)
    expect_mem = {addr = 0x4265338c, mask = 0xff00, eq = 0x0700}   a ColdFire word (mem.cf.peek) under a mask;
                                   `symbol = "NAME", module = "MODULE-ID"` instead of `addr`: a symbol of the
                                   image's plan (the module's static; `module` is optional)
    expect_text = {rows = "MENU_ABOUT", count = "MENU_ABOUT_N", stride = 24, has = ["RUNTIME {runtime}"]}
                                   the text rows a module or the system package keeps in RAM (ROWS and COUNT: a patch-plan symbol or a host-directory id,
                                   NUL-terminated, STRIDE bytes each, COUNT rows) must
                                   have every `has` string as a row; `{runtime}` is the runtime version of sdk/sdk.toml
    expect_dsp = {addr = 0x255970, hex = "07"}                     DSP memory bytes (dsp.peek) from addr
    stress = {seed = 1, actions = 40}       seeded random inputs, health after each

`device = "dt2"` on a step limits it to one device. A module test file has `[test]` (`name`, `devices`, `quick`) and
`[[step]]`.

The daemon comes from `tools/emulator/native_emu.py --daemon --build-only` for the device's generated core (cached; shares the
machine through benchlock). Ready inputs must be fresh: SOURCE.json must say `intc_force: false` and name the base .syx.
"""

from __future__ import annotations

import argparse
import contextlib
import json
import os
import subprocess
import sys
import time
import tomllib
from collections.abc import Iterator
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent

from tools import python_env  # noqa: E402
from tools.control.digi_client import EmuError  # noqa: E402
from tools.control.emu_session import (  # noqa: E402
    DEFAULT_STALL_MS,
    GOLDENS,
    OUT,
    SHARED_CACHE,
    Cell,
    Failure,
    Goldens,
    HarnessError,
    LoadFailure,
    Session,
    daemon_binary,
    firmware_inputs,
)
from tools.patchkit import modroots, pk_device, pk_dsp_budget  # noqa: E402

# tools/patchkit/pk_emud_pgo.py reads these names through this module; it goes with its PGO PR, then this line goes too.
_ = (Cell, Goldens, Session, daemon_binary, firmware_inputs)

TOURS = ROOT / "tests" / "patchkit" / "smoke" / "tours"


DEFAULT_MATRIX = ROOT / "tests" / "patchkit" / "smoke" / "matrix.toml"


MAX_JOBS = 6


MIN_JOBS = 4


def part_jobs(parts: int) -> int:
    """How many of PARTS independent parts of one scenario (each boots its own daemon) run at once:
    DIGIKIT_PART_JOBS, else all of them."""
    env = os.environ.get("DIGIKIT_PART_JOBS")
    return max(1, min(parts, int(env))) if env else max(1, parts)


def performance_cores() -> int:
    """Logical performance cores (Apple silicon: the efficiency cores run a coupled daemon several times slower)."""
    try:
        out = subprocess.run(
            ["sysctl", "-n", "hw.perflevel0.logicalcpu"],
            capture_output=True,
            text=True,
            timeout=5,
        ).stdout.strip()
        return max(int(out), 1)
    except (OSError, ValueError, subprocess.SubprocessError):
        return os.cpu_count() or 2


def default_jobs(n: int) -> int:
    """Processes to run side by side: the free performance cores / 2 (a coupled daemon keeps two threads busy: the
    ColdFire and the DSP worker), at most MAX_JOBS, and never fewer than MIN_JOBS (bounded by the cores / 2) when
    there are two or more parts: a busy machine slows the parts down, but running them in sequence is slower.
    DIGI_JOBS replaces all that."""
    cap = os.environ.get("DIGI_JOBS")  # set by the Nx launcher
    if cap:
        return max(1, min(n, int(cap)))
    cores = performance_cores()
    free = cores - os.getloadavg()[0]
    floor = min(MIN_JOBS, max(1, cores // 2))
    return max(1, min(n, max(int(free // 2), floor), MAX_JOBS))


def parse_cell(text: str) -> Cell:
    """`dt2-1.17:core/fx,test/cf-demo` (no module part: stock)."""
    head, _, mods = text.partition(":")
    device, _, firmware = head.partition("-")
    return Cell(device, firmware, [m for m in mods.split(",") if m and m != "stock"])


def load_matrix(path: Path) -> list[Cell]:
    data = tomllib.loads(path.read_text())
    cells = []
    for c in data.get("cell", []):
        cells.append(
            Cell(
                c["device"],
                c["firmware"],
                list(c.get("modules", [])),
                int(c.get("stall_ms", DEFAULT_STALL_MS)),
            )
        )
    return cells


def smoke_segments(path: Path | None = None) -> list[tuple[str, list[dict[str, Any]]]]:
    data = tomllib.loads((path or TOURS / "smoke.toml").read_text())
    return [(s["name"], s.get("step", [])) for s in data["segment"]]


def module_tests(
    modules: list[str], device: str, quick_only: bool
) -> Iterator[tuple[str, list[dict[str, Any]]]]:
    for mod in modules:
        for f in sorted((modroots.module_dir(mod) / "tests").glob("*.toml")):
            data = tomllib.loads(f.read_text())
            t = data.get("test", {})
            if device not in t.get("devices", list(pk_device.ready_firmware())):
                continue
            if quick_only and not t.get("quick", True):
                continue
            yield (
                f"{mod.replace('/', '.')}.{t.get('name', f.stem)}",
                data.get("step", []),
            )


def stock_busy(cell: Cell, cache_dir: Path = SHARED_CACHE) -> float:
    """Mean busy DSP instructions per block of the stock firmware of this device and OS, same window. Cached per
    daemon binary in OUT/dsp/stock-DEV-FW.json (the engine changes the number; the key is the binary's size and
    mtime)."""
    exe = daemon_binary(cell.device, firmware_inputs(cell)[0])
    st = exe.stat()
    key = f"{exe}:{st.st_size}:{st.st_mtime_ns}"
    path = OUT / "dsp" / f"stock-{cell.device}-{cell.firmware}.json"
    with contextlib.suppress(OSError, ValueError):
        rec = json.loads(path.read_text())
        if rec.get("key") == key:
            return float(rec["busy_mean"])
    stock = Cell(cell.device, cell.firmware, [], cell.stall_ms)
    with Session(
        stock, Goldens(), run_name=f"dsp-stock-{stock.slug}", cache_dir=cache_dir
    ) as session:
        session.open()
        mean, worst = session.measure_dsp()
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(f".{os.getpid()}.tmp")
    tmp.write_text(
        json.dumps({"key": key, "busy_mean": mean, "busy_max_window": worst})
    )
    tmp.replace(path)
    return mean


def memory_readout(session: Session) -> dict[str, Any] | None:
    """Static patch memory of the session's image (tools/patchkit/pk_mem.py) from the plan `patchkit patch` wrote next to
    it; None for the stock image or an image without a plan."""
    from tools.patchkit import pk_mem

    plan = session.image.with_suffix(".plan.json") if session.image else None
    if not session.cell.modules or plan is None or not plan.is_file():
        return None
    cell = session.cell
    return pk_mem.usage(
        pk_mem.port_regions(cell.device, cell.firmware), json.loads(plan.read_text())
    )


def dsp_budget_check(session: Session, budget_pct: float) -> dict[str, Any]:
    """Measure the cell, judge it against the stock baseline, record the check and OUT/dsp/CELL.json."""
    cell = session.cell
    session.segment = "dsp-budget"
    try:
        mean, worst = session.measure_dsp()
        stock = mean if not cell.modules else stock_busy(cell)
        report = pk_dsp_budget.judge(cell.device, mean, worst, stock, budget_pct)
    except (Failure, EmuError, HarnessError) as e:
        session.check("measure", False, str(e))
        session.segment = ""
        return {}
    report["cell"] = cell.name
    report["memory"] = memory_readout(session)
    session.check("projected high load", report["ok"], pk_dsp_budget.summary(report))
    session.segment = ""
    (OUT / "dsp").mkdir(parents=True, exist_ok=True)
    (OUT / "dsp" / f"{cell.slug}.json").write_text(json.dumps(report, indent=1))
    return report


def run_cell(
    cell: Cell,
    goldens: Goldens,
    update: bool = False,
    tests: str = "all",
    seed: int | None = None,
    stress_actions: int | None = None,
    log_dir: Path = OUT,
    dsp_budget: float | None = pk_dsp_budget.DEFAULT_BUDGET_PCT,
) -> tuple[bool, str, Session]:
    """Run a cell; (passed, one-line summary, session). The session's `checks` hold the detail."""
    log_dir.mkdir(parents=True, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S")
    log = log_dir / f"{stamp}-{cell.slug}.jsonl"
    started = time.monotonic()
    session = Session(cell, goldens, update=update, log=log, cache_dir=SHARED_CACHE)
    failed: list[str] = []
    try:
        with session:
            session.open()
            segments: list[tuple[str, list[dict[str, Any]]]] = []
            if tests in ("all", "smoke"):
                for name, steps in smoke_segments():
                    steps = [dict(s) for s in steps]
                    for s in steps:
                        if "stress" in s:
                            s["stress"] = {
                                **s["stress"],
                                **({"seed": seed} if seed is not None else {}),
                                **(
                                    {"actions": stress_actions}
                                    if stress_actions
                                    else {}
                                ),
                            }
                    segments.append((name, steps))
            if tests in ("all", "quick"):
                segments.extend(
                    module_tests(cell.modules, cell.device, tests == "quick")
                )
            for name, steps in segments:
                if not session.run_segment(name, steps):
                    failed.append(name)
            if dsp_budget is not None:
                before = len(session.checks)
                dsp_budget_check(session, dsp_budget)
                if not all(c.ok for c in session.checks[before:]):
                    failed.append("dsp-budget")
    except HarnessError as e:
        return False, f"FAIL {cell.name}: setup: {e}", session
    except LoadFailure as e:
        return (
            False,
            f"FAIL {cell.name}: load: {e} [log {log.relative_to(ROOT)}]",
            session,
        )
    finally:
        if update:
            goldens.save()
    secs = time.monotonic() - started
    n = len(session.checks)
    if failed:
        first = next(c for c in session.checks if not c.ok)
        return (
            False,
            f"FAIL {cell.name}: {len(failed)} segment(s) failed ({', '.join(failed)}); first: {first.name}: "
            f"{first.detail} [{secs:.0f} s, log {log.relative_to(ROOT)}]",
            session,
        )
    return (
        True,
        f"PASS {cell.name}: {n} checks in {secs:.0f} s (load {session.timings.get('load_s', 0):.1f} s, "
        f"{session.load_report.get('start_used', '?')}) [log {log.relative_to(ROOT)}]",
        session,
    )


def _run_one(
    cell: Cell, goldens: Goldens, a: argparse.Namespace
) -> tuple[bool, str, list[str]]:
    """A cell in this process; (passed, summary line, failed check lines)."""
    ok, line, session = run_cell(
        cell,
        goldens,
        a.update,
        a.tests,
        a.seed,
        a.stress_actions,
        dsp_budget=None if a.no_dsp_budget else a.dsp_budget,
    )
    bad = [f"{c.name}: {c.detail}" for c in session.checks if not c.ok]
    return ok, line, bad


def _run_cells_parallel(
    cells: list[Cell], a: argparse.Namespace, argv: list[str], jobs: int
) -> list[tuple[bool, str, list[str]]]:
    """One child process per cell, JOBS at a time (each has its own daemons; the boot cache and card are shared and
    a lock lets the first process boot a given image cold while the others wait for the cached pair). Results come
    back in matrix order."""
    base = []
    skip = False
    for x in argv:
        if skip:
            skip = False
            continue
        if x in ("--jobs", "--index", "--result"):
            skip = True
            continue
        if x.startswith(("--jobs=", "--index=", "--result=")):
            continue
        if x != "run":
            base.append(x)
    results: list[tuple[bool, str, list[str]] | None] = [None] * len(cells)
    running: dict[int, tuple[subprocess.Popen[bytes], Path, Path, float]] = {}
    queue = list(range(len(cells)))
    work = OUT / "cells"
    work.mkdir(parents=True, exist_ok=True)
    print(f"{len(cells)} cells, {jobs} at a time", flush=True)
    while queue or running:
        while queue and len(running) < jobs:
            i = queue.pop(0)
            res = work / f"{os.getpid()}-{i}.json"
            res.unlink(missing_ok=True)
            log = work / f"{os.getpid()}-{i}.log"
            with log.open("wb") as f:
                p = subprocess.Popen(
                    [
                        sys.executable,
                        "-u",
                        "-m",
                        "tools.patchkit.pk_harness",
                        "run",
                        *base,
                        "--index",
                        str(i),
                        "--jobs",
                        "1",
                        "--result",
                        str(res),
                    ],
                    stdout=f,
                    stderr=subprocess.STDOUT,
                    cwd=ROOT,
                    env=python_env(),
                )
            running[i] = (p, res, log, time.monotonic())
        time.sleep(0.5)
        for i, (p, res, log, t0) in list(running.items()):
            rc = p.poll()
            if rc is None:
                continue
            del running[i]
            try:
                rec = json.loads(res.read_text())
                results[i] = (rec["ok"], rec["line"], rec["bad"])
            except (OSError, ValueError, KeyError):
                tail = " | ".join(
                    log.read_text(errors="replace").strip().splitlines()[-3:]
                )
                how = f"signal {-rc}" if rc < 0 else f"exit {rc}"
                results[i] = (
                    False,
                    f"FAIL {cells[i].name}: the cell process ended with no result ({how}) after "
                    f"{time.monotonic() - t0:.0f} s; last output: {tail} [{log.relative_to(ROOT)}]",
                    [],
                )
            print(results[i][1], flush=True)  # type: ignore[index]
    return [r for r in results if r is not None]


def main(argv: list[str]) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--matrix", type=Path, default=DEFAULT_MATRIX)
    r.add_argument(
        "--cell",
        action="append",
        default=[],
        help="DEV-FW:mod,mod (stock when no modules)",
    )
    r.add_argument(
        "--update",
        action="store_true",
        help="record the frame goldens instead of comparing",
    )
    r.add_argument(
        "--goldens",
        type=Path,
        default=GOLDENS,
        help="the golden hash file (default tests/patchkit/smoke/goldens.json; a copy lets you see a mismatch without touching the real one)",
    )
    r.add_argument("--tests", choices=("smoke", "quick", "all"), default="all")
    r.add_argument("--seed", type=int)
    r.add_argument("--stress-actions", type=int)
    r.add_argument(
        "--jobs",
        type=int,
        default=0,
        help="cells in parallel processes (default: free cores / 2, at most 6; 1 runs them here, in order)",
    )
    r.add_argument(
        "--dsp-budget",
        type=float,
        default=pk_dsp_budget.DEFAULT_BUDGET_PCT,
        help="fail a cell whose projected real DSP load (high bound, held note) exceeds this percent (default 85)",
    )
    r.add_argument(
        "--no-dsp-budget", action="store_true", help="skip the DSP budget measurement"
    )
    r.add_argument("--result", type=Path, help=argparse.SUPPRESS)
    r.add_argument(
        "--index", type=int, help=argparse.SUPPRESS
    )  # a child: run cell N of the list
    sub.add_parser("list").add_argument("--matrix", type=Path, default=DEFAULT_MATRIX)
    a = p.parse_args(argv)
    cells = [parse_cell(c) for c in getattr(a, "cell", [])] or load_matrix(a.matrix)
    if a.cmd == "list":
        for c in cells:
            print(c.name)
        return 0
    started = time.monotonic()
    done: list[str] = []
    _announce_signals(cells, done)
    if (
        a.result is not None
    ):  # a child of a parallel run: one cell, the record goes to a file
        ok, line, bad = _run_one(cells[a.index], Goldens(a.goldens), a)
        print(line, flush=True)
        a.result.write_text(json.dumps({"ok": ok, "line": line, "bad": bad}))
        return 0 if ok else 1
    jobs = a.jobs or default_jobs(len(cells))
    if jobs > 1 and len(cells) > 1:
        results = _run_cells_parallel(cells, a, argv, jobs)
    else:
        goldens = Goldens(a.goldens)
        results = []
        for cell in cells:
            res = _run_one(cell, goldens, a)
            print(res[1], flush=True)
            done.append(cell.name)
            results.append(res)
    passed = sum(1 for ok, _, _ in results if ok)
    for ok, line, bad in results:
        if not ok:
            print(f"  {line[:240]}")
            for b in bad[:6]:
                print(f"    {b}")
    complete = len(results) == len(cells)
    _dsp_table(cells, a)
    print(
        f"{'PASS' if passed == len(cells) and complete else 'FAIL'}: {passed} of {len(cells)} cells passed"
        f"{'' if complete else f' ({len(cells) - len(results)} did not run)'}, wall {time.monotonic() - started:.0f} s",
        flush=True,
    )
    return 0 if passed == len(cells) and complete else 1


def _dsp_table(cells: list[Cell], a: argparse.Namespace) -> None:
    """The DSP budget of every cell that ran: a table on stdout and OUT/dsp-budget.json."""
    if getattr(a, "no_dsp_budget", False):
        return
    rows = []
    for c in cells:
        with contextlib.suppress(OSError, ValueError):
            rows.append(json.loads((OUT / "dsp" / f"{c.slug}.json").read_text()))
    if not rows:
        return
    print(
        "DSP budget (busy instructions per block; projected real load = busy x cycles/instruction factor / 666,667):"
    )
    print(f"  {'cell':<58} {'busy':>8} {'added':>7} {'nominal':>8} {'high':>7}  gate")
    for r in rows:
        print(
            f"  {r['cell']:<58} {r['busy_mean']:>8.0f} {r['added_instructions_per_block']:>+7.0f} "
            f"{r['load_nominal_pct']:>7.1f}% {r['load_high_pct']:>6.1f}%  {'ok' if r['ok'] else 'FAIL'} (<= {r['budget_pct']:g}%)"
        )
    (OUT / "dsp-budget.json").write_text(json.dumps(rows, indent=1))


def _announce_signals(cells: list[Cell], done: list[str]) -> None:
    """A signal (the shell's timeout, a closed terminal) used to end the run silently: say so, with the progress."""
    import signal

    def handler(signum: int, _frame: object) -> None:
        name = signal.Signals(signum).name
        print(
            f"INTERRUPTED by {name} after {len(done)} of {len(cells)} cells; not finished: "
            f"{[c.name for c in cells if c.name not in done][:6]}",
            file=sys.stderr,
            flush=True,
        )
        sys.exit(128 + signum)

    for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
        signal.signal(sig, handler)


if __name__ == "__main__":
    os.chdir(ROOT)
    sys.exit(main(sys.argv[1:]))
