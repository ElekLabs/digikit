"""`mise run hw:test`: the hardware test suite of the device-test image (README.md in this folder).

    mise run hw:test -- --port Digitakt --scratch-ok [ID ...] [--failed] [--soak MIN]
    mise run hw:test -- --emu [ID ...]                     # the same tests on the emulator (headless), the validation of the suite

stdout: one line per test (`PASS id 1.2s`, `FAIL id: reason`, `SKIP id: reason`) and one summary line. Everything else goes to
out/runs/hw/<time>/: results.json, one folder per test (WAVs, PNGs, metrics.json), log.jsonl (the device log of the run).
"""

from __future__ import annotations

import argparse
import contextlib
import importlib
import json
import signal
import sys
import time
import traceback
from pathlib import Path
from typing import Any

from tools.device.hwtest import screen
from tools.device.hwtest.cases import ORDER
from tools.device.hwtest.digikit import Digikit
from tools.device.hwtest.guard import Policy
from tools.device.hwtest.health import Health, Log
from tools.device.hwtest.panel import Panel
from tools.device.hwtest.scene import Fail, Scene, emu_prep
from tools.device.hwtest.target import EmuTarget, HwTarget, Target

ROOT = Path(__file__).resolve().parents[3]
RUNS = ROOT / "out" / "runs" / "hw"
SCRATCH_LINE = "hw:test changes the current project: load the scratch project of tools/device/hwtest/README.md, then run again with --scratch-ok"
EMU_SLOWDOWN = 4  # an emulated second takes up to this many wall seconds


class Skip(Exception):
    pass


class Ctx:
    """What a test gets: the target, the panel, the scene, DIGIKIT settings, the log and health, its folder and the run's options."""

    def __init__(
        self,
        t: Target,
        p: Panel,
        dk: Digikit,
        log: Log,
        health: Health,
        args: argparse.Namespace,
    ):
        self.t, self.p, self.dk, self.log, self.health, self.args = (
            t,
            p,
            dk,
            log,
            health,
            args,
        )
        self.out = RUNS
        self.s = Scene(t, p, RUNS)
        self.metrics: dict[str, Any] = {}

    def check(self, ok: bool, why: str) -> None:
        if not ok:
            raise Fail(why)

    def skip(self, why: str) -> None:
        raise Skip(why)

    def diagnose(self, name: str) -> dict[str, Any]:
        """What the device says now (for a failure): HEALTH, the guard counters, the settings, INFO and a screenshot."""
        d: dict[str, Any] = {}
        for k, f in (
            ("poll", self.log.poll),
            ("health", self.health.summary),
            (
                "settings",
                lambda: {key: v.hex() for key, v in self.p.settings().items()},
            ),
            ("info", self.t.uploader().info),
        ):
            try:
                v = f()
                d[k] = v if k != "poll" else len(v)
            except Exception as e:  # noqa: BLE001  a diagnosis must not fail the teardown
                d[k] = f"error: {e}"
        with contextlib.suppress(Exception):
            self.s.screenshot(f"{name}-screen")
        (self.s.out / f"{name}-diagnosis.json").write_text(
            json.dumps(d, indent=1, default=str) + "\n"
        )
        return d


PREFLIGHT_PEAK = 0.002  # a note of track 1 must reach this in the capture


def audio_preflight(ctx: Ctx, run: Path) -> str:
    """Before the audio tests: a short note on track 1 must show up in the capture. Returns why not (one line), or "" when it does."""
    s = ctx.s
    s.out = run
    try:
        s.stop()
        x = s.note_capture("preflight", [(0, 60, 110)], 400, tail_ms=200)
    except SystemExit as e:  # no audio input device
        return f"audio capture unavailable ({e}); the audio tests did not run"
    except Exception as e:  # noqa: BLE001
        return f"audio capture failed ({type(e).__name__}: {e}); the audio tests did not run"
    from tools.device.hwtest import audio

    pk = audio.peak(audio.mono(x)) if len(x) else 0.0
    if pk >= PREFLIGHT_PEAK:
        return ""
    if ctx.t.kind == "hw" and pk == 0.0:
        return (
            "the audio capture is digital silence (exactly 0.0): macOS gives this app no audio input (Microphone permission, "
            "System Settings > Privacy & Security > Microphone); the audio tests did not run"
        )
    return f"a note on track 1 does not reach the capture (peak {pk:.4f}): check track 1's sample and level; the audio tests did not run"


def _ids(args: argparse.Namespace) -> list[str]:
    if args.failed:
        last = RUNS / "last.json"
        if not last.is_file():
            raise SystemExit("--failed: no earlier run (out/runs/hw/last.json)")
        doc = json.loads(last.read_text())
        return [k for k, v in doc["tests"].items() if v["status"] == "FAIL"] or []
    ids = args.ids or ORDER
    bad = [i for i in ids if i not in ORDER]
    if bad:
        raise SystemExit(f"unknown test id {bad}; known: {' '.join(ORDER)}")
    return [i for i in ORDER if i in ids]


def _open(args: argparse.Namespace, run: Path) -> tuple[Target, Any]:
    policy = Policy()
    if args.emu:
        from tools.device.hwtest import emu

        e = emu.reuse() if args.keep_emu else None
        args.prepared = e is not None
        if e is None:
            e = emu.start(emu.KEEP if args.keep_emu else run)
        return EmuTarget(policy, e), e
    return HwTarget(policy, args.port, args.audio), None


def params_check(s: Scene, before: dict[str, Any]) -> list[str]:
    """The self-check of the run: the knobs the run left changed (the PARAM_CHANGE journal) and what of the project's parameters is not as
    it was at the start (`Scene.fingerprint`). Empty when everything is back."""
    bad = [f"knob left changed: {d}" for d in s.p.dirty()]
    now = s.fingerprint()
    for k, v in before.items():
        if now.get(k) == v:
            continue
        if isinstance(v, list):
            w = now.get(k) or []
            diff = [
                f"track {i // 36 + 1} words {2 * (i % 36)}/{2 * (i % 36) + 1}: {a:#010x} -> {b:#010x}"
                for i, (a, b) in enumerate(zip(v, w, strict=False))
                if a != b
            ]
            bad.append(f"{k} changed: {'; '.join(diff[:8])}")
        else:
            bad.append(f"{k} looks different")
    return bad


def teardown(
    t: Target,
    p: Panel | None,
    dk: Digikit | None,
    s: Scene | None,
    level: int | None,
    before: dict[str, Any] | None = None,
) -> list[str]:
    """Stop the transport, let go of every key and note, put back the DIGIKIT settings, the patterns the run selected (FUNC + NO: every
    knob, trig and the tempo from the temp area) and the log level, then check the project's parameters against the start. Every step
    runs even when one fails; returns what did not work."""
    t.deadline = None
    bad: list[str] = []

    def step(name: str, f: Any) -> None:
        try:
            f()
        except Exception as e:  # noqa: BLE001
            bad.append(f"{name}: {e}")

    if p is not None:
        step("release keys", p.release_all)
        if s is not None:
            step("stop", s.stop)
        step("notes off", p.all_off)
    if dk is not None:
        step("restore DIGIKIT settings", lambda: _restore(dk, bad))
    if s is not None:
        step("restore patterns", s.restore)
        if before is not None:
            step("parameter self-check", lambda: bad.extend(params_check(s, before)))
    if p is not None and level is not None:
        step("log level", lambda: p.logcfg(level))
    if p is not None:
        step("home", lambda: p.taps("NO", 3, after_ms=100))
    return bad


def _restore(dk: Digikit, bad: list[str]) -> None:
    left = dk.restore()
    if left:
        bad.append(f"DIGIKIT settings not restored: {left}")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    where = ap.add_mutually_exclusive_group(required=True)
    where.add_argument(
        "--port", help="MIDI port name substring of the Digitakt II (e.g. Digitakt)"
    )
    where.add_argument(
        "--emu",
        action="store_true",
        help="a private headless emulator on the same image",
    )
    ap.add_argument(
        "ids", nargs="*", help=f"tests to run (default all: {' '.join(ORDER)})"
    )
    ap.add_argument(
        "--scratch-ok",
        action="store_true",
        help="the device: the loaded project is the scratch project and may change",
    )
    ap.add_argument(
        "--failed",
        action="store_true",
        help="run only the tests that failed in the last run",
    )
    ap.add_argument(
        "--soak",
        type=float,
        default=1.0,
        metavar="MIN",
        help="minutes of the soak test (default 1)",
    )
    ap.add_argument(
        "--audio", help="audio input name substring (default: the MIDI port's)"
    )
    ap.add_argument(
        "--part",
        action="append",
        help="tuning: run only this part of a test (xfade: transport crossfade speed_lock playhead samp_list)",
    )
    ap.add_argument(
        "--keep-emu",
        action="store_true",
        help="--emu: reuse the emulator a previous --keep-emu run left running, keep it",
    )
    ap.add_argument(
        "--learn-marks",
        action="store_true",
        help="--emu only: record the screen marks into marks.json",
    )
    args = ap.parse_intermixed_args(argv)
    if args.port and not args.scratch_ok:
        print(SCRATCH_LINE)
        return 2
    if args.learn_marks and not args.emu:
        raise SystemExit("--learn-marks runs on the emulator only")
    ids = _ids(args)
    if not ids:
        print("hw:test: nothing to run (no failures in the last run)")
        return 0
    stamp = time.strftime("%Y%m%d-%H%M%S")
    run = RUNS / stamp
    run.mkdir(parents=True, exist_ok=True)
    signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
    t0 = time.monotonic()
    results: dict[str, dict[str, Any]] = {}
    notes: list[str] = []
    t, e = _open(args, run)
    p = dk = s = None
    level = None
    before: dict[str, Any] | None = None
    aborted = ""
    try:
        up = t.uploader()
        info = up.info()
        if info["safe"]:
            raise SystemExit(
                "the device is in safe mode: the suite does not run (DIGIKIT > ABOUT tells why)"
            )
        t.policy.remember_selection([m["name"] for m in up.modules()["modules"]])
        log = Log(up)
        health = Health(up, log)
        p = Panel(t, log)
        p.dump_dir = run
        level = p.logcfg()["default"]
        p.logcfg(4)  # debug: PARAM_CHANGE (the knob read-back)
        if args.learn_marks:
            p.learn = {}
        dk = Digikit(p)
        ctx = Ctx(t, p, dk, log, health, args)
        s = ctx.s
        if args.emu and not getattr(args, "prepared", False):
            s.out = run
            emu_prep(s)
        if args.learn_marks:
            from tools.device.hwtest import learn

            learn.run(ctx)
            screen.save_marks(p.learn or {})
            print(
                f"hw:test: {len(p.learn or {})} marks -> {screen.MARKS_FILE.relative_to(ROOT)}"
            )
            return 0
        if any(i != "boot" for i in ids):
            before = s.fingerprint()  # the project's parameters at the start, for the self-check of the teardown
            why = audio_preflight(ctx, run)
            if why:
                aborted = why  # the summary line says it once
                ids = [i for i in ids if i == "boot"]
        for tid in ids:
            mod = importlib.import_module(f"tools.device.hwtest.cases.{tid}")
            out = run / tid
            out.mkdir(exist_ok=True)
            s.out = out
            ctx.metrics = {}
            limit = getattr(mod, "TIMEOUT_S", 300) * (EMU_SLOWDOWN if args.emu else 1)
            if tid == "soak":
                limit += args.soak * 60 * (EMU_SLOWDOWN if args.emu else 1)
            t.deadline = time.monotonic() + limit
            ts = time.monotonic()
            status, reason = "PASS", ""
            try:
                mod.run(ctx)
            except Skip as x:
                status, reason = "SKIP", str(x)
            except Fail as x:
                status, reason = "FAIL", str(x)
            except KeyboardInterrupt:
                status, reason = "FAIL", "interrupted"
                aborted = "interrupted"
            except Exception as x:  # noqa: BLE001  any error fails this test, with its trace in the folder
                status, reason = "FAIL", f"{type(x).__name__}: {x}"
                (out / "error.txt").write_text(traceback.format_exc())
            t.deadline = None
            dt = time.monotonic() - ts
            if status == "FAIL":
                ctx.diagnose("fail")
                with contextlib.suppress(Exception):
                    p.release_all()
                    p.all_off()
                    s.stop()
            bad = [] if aborted else health.anomalies()
            if bad and status == "PASS":
                status, reason = "FAIL", "; ".join(bad)
            results[tid] = {
                "status": status,
                "seconds": round(dt, 1),
                "reason": reason,
                "metrics": ctx.metrics,
            }
            (out / "metrics.json").write_text(
                json.dumps(results[tid], indent=1, default=str) + "\n"
            )
            line = (
                f"PASS {tid} {dt:.1f}s"
                if status == "PASS"
                else f"{status} {tid}: {reason.splitlines()[0][:200]}"
            )
            print(line, flush=True)
            if bad:
                aborted = "device anomaly: " + "; ".join(bad)
            if aborted:
                break
    except KeyboardInterrupt:
        aborted = "interrupted"
    finally:
        notes = teardown(t, p, dk, s, level, before)
        if p is not None:
            with contextlib.suppress(Exception):
                (run / "log.jsonl").write_text(
                    "".join(json.dumps(d) + "\n" for d in p.log.kept)
                )
        t.close()
        if e is not None:
            from tools.device.hwtest import emu as E

            E.detach(e) if args.keep_emu else E.stop(e)
    failed = [k for k, v in results.items() if v["status"] == "FAIL"]
    doc = {
        "run": stamp,
        "target": "emu" if args.emu else f"port {args.port}",
        "tests": results,
        "aborted": aborted,
        "teardown": notes,
        "knobs_restored": s.restored if s is not None else [],
        "sent": dict(t.sent),
        "seconds": round(time.monotonic() - t0, 1),
    }
    (run / "results.json").write_text(json.dumps(doc, indent=1, default=str) + "\n")
    if results:
        (RUNS / "last.json").write_text(json.dumps(doc, indent=1, default=str) + "\n")
    passed = sum(v["status"] == "PASS" for v in results.values())
    extra = f"; ABORTED: {aborted}" if aborted else ""
    extra += f"; TEARDOWN: {'; '.join(notes)}" if notes else ""
    print(
        f"hw:test {doc['target']}: {passed} passed, {len(failed)} failed, {len(results) - passed - len(failed)} skipped "
        f"({doc['seconds']:.0f}s) -> {run.relative_to(ROOT)}{extra}"
    )
    return 1 if failed or aborted or notes else 0


if __name__ == "__main__":
    sys.exit(main())
