"""Slot lock for builds and timed runs (out/.benchlock).

Builds hold one of N shared slots: at most N at once machine-wide (N = DIGI_BENCH_SLOTS,
default DEFAULT_SLOTS). Emulator tasks hold the "emulator" mode: no counted slot (the emulator
slots of tools/devtools/emu-slot.mjs bound them), they only wait while an exclusive holder or
exclusive waiter exists, and register so that an exclusive acquirer waits until they finish.
Timed runs hold the lock exclusive: they wait until no holder of any mode is left. Waiters queue FIFO across processes, except the
merge-slot holder's lane: it goes first and may take one slot above N (queue_order). An exclusive waiter at the head blocks every shared
acquirer behind it (writer preference).

A holder exports DIGI_BENCH_SLOT=held, DIGI_BENCH_HOLDER=<pid>:<start> and DIGI_BENCH_LOCK=<lock
path> to its children (and this process); the marker applies only to that lock. A nested
shared acquisition under a live holder takes no second slot,
since N holders that each hold one slot and wait for another would deadlock. An exclusive
acquisition under a live holder cannot be granted (it would wait for its own caller) and
raises NestedExclusive at once, naming the outer holder.

tools/nx/gate.mjs holds no slot. A gate's host chain and its device command each take their
own slot through nx.mjs, so one gate can hold two slots. That is safe: no slot holder waits
on a sibling launch, so every holder finishes and frees its slot.

State lives in files beside the lock path, all changed under a short flock on
`<lock>.gate`: a holder sidecar `<lock>.d/<pid>.<n>.json` and a queue ticket
`<lock>.q/<seq>.<pid>.<n>.json`, each written to a temp file and renamed. A holder or
waiter whose process is dead (its pid is gone, or the pid now has another start time) is
dropped by the next acquirer or by `status`, so a killed process never leaks a slot.

Rollout compatibility with the earlier readers-writer protocol (older sessions run old code
for hours): a shared holder also holds LOCK_SH on `<lock>` and an exclusive holder LOCK_EX,
so old exclusive runs exclude new shared ones and the reverse. The earlier code held
`<lock>.gate` for the whole wait of an exclusive acquirer, so the gate is taken with
LOCK_NB and retried (honouring the timeout) and the waiter prints whom it waits for.

    with benchlock.hold("exclusive", "pgo bench") as h: ...
    uv run python -m tools.devtools.benchlock status
    uv run python -m tools.devtools.benchlock run --shared --label build -- cargo build

Heavy mode (tools/devtools/heavy_admission.py): a whole device or integration run holds one of
N heavy-run slots (DIGI_HEAVY_SLOTS, default 3), a class apart from the build slots: heavy holders
and waiters never count against or block builds, so the builds inside a heavy run keep taking build
slots, and a heavy run inside a heavy run (the gate calling the Nx launcher) takes no second slot.
The queue order is the same (merge gate first). A waiter prints "waiting for a heavy-run slot (N ahead)"
whenever N changes.

Waits: when a hold that took the lock itself ends (nested holds and BENCHLOCK=0 write none), one JSON line goes to `<lock>.waits.jsonl` (`at`, `mode`, `label`,
`lane`, `waited_s`, `held_s`). Over 5 MB the file is renamed to `<name>.1` first.

Env: BENCHLOCK=0 disables (no-op); BENCHLOCK_PATH overrides the lock file;
DIGI_BENCH_SLOTS sets the shared slot count; DIGI_HEAVY_SLOTS the heavy-run slot count.
"""

from __future__ import annotations

import argparse
import contextlib
import itertools
import json
import os
import signal
import subprocess
import sys
import threading
import time
from collections.abc import Iterator
from pathlib import Path

from tools.devtools import heavy_admission, qos
from tools.devtools import portable_flock as fcntl

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_PATH = ROOT / "out" / ".benchlock"
POLL_S = 0.05
DEFAULT_SLOTS = 4
WAITS_MAX_BYTES = 5 * 1024 * 1024
STALE_FILE_S = 5.0
START_TTL_S = 2.0
SLOTS_ENV = "DIGI_BENCH_SLOTS"
SLOT_ENV = "DIGI_BENCH_SLOT"
HOLDER_ENV = "DIGI_BENCH_HOLDER"
LOCK_ENV = "DIGI_BENCH_LOCK"
MODES = ("shared", "exclusive", "emulator", heavy_admission.MODE)
HEAVY_HOLDER_ENV = "DIGI_HEAVY_HOLDER"
GATE_MARK = "  [merge gate]"
_counter = itertools.count()


class LockTimeout(TimeoutError):
    pass


def lock_path(path: str | os.PathLike[str] | None = None) -> Path:
    if path is not None:
        return Path(path)
    return Path(os.environ.get("BENCHLOCK_PATH") or DEFAULT_PATH)


def disabled() -> bool:
    return os.environ.get("BENCHLOCK") == "0"


def _sidecar_dir(path: Path) -> Path:
    return path.with_name(path.name + ".d")


def _waits_path(path: Path) -> Path:
    return path.with_name(path.name + ".waits.jsonl")


def _gate_path(path: Path) -> Path:
    return path.with_name(path.name + ".gate")


def _alive(pid: int) -> bool:
    if os.name == "nt":
        # os.kill(pid, 0) on Windows sends CTRL_C_EVENT instead of testing the pid.
        return _alive_windows(pid)
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def _alive_windows(pid: int) -> bool:
    # Windows only; the check also stops mypy on other platforms from checking the ctypes names below
    if sys.platform != "win32":
        raise OSError("_alive_windows runs on Windows only")
    import ctypes

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    handle = kernel32.OpenProcess(
        0x1000, False, pid
    )  # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return ctypes.get_last_error() == 5  # ERROR_ACCESS_DENIED: it exists
    try:
        code = ctypes.c_ulong()
        if not kernel32.GetExitCodeProcess(handle, ctypes.byref(code)):
            return True
        return code.value == 259  # STILL_ACTIVE
    finally:
        kernel32.CloseHandle(handle)


def slots() -> int:
    """The shared slot count: DIGI_BENCH_SLOTS, else DEFAULT_SLOTS."""
    try:
        return max(1, int(os.environ[SLOTS_ENV]))
    except (KeyError, ValueError):
        return DEFAULT_SLOTS


def _queue_dir(path: Path) -> Path:
    return path.with_name(path.name + ".q")


_starts: dict[int, tuple[float, str | None]] = {}


def _start_time(pid: int) -> str | None:
    """An opaque token of when `pid` started; None when this host cannot tell."""
    cached = _starts.get(pid)
    if cached is not None and time.monotonic() - cached[0] < START_TTL_S:
        return cached[1]
    token: str | None = None
    if sys.platform.startswith("linux"):
        try:
            stat = Path(f"/proc/{pid}/stat").read_text()
            token = stat.rsplit(")", 1)[1].split()[19]  # field 22: start in ticks
        except (OSError, IndexError):
            token = None
    elif os.name != "nt":
        try:
            out = subprocess.run(
                ["ps", "-o", "lstart=", "-p", str(pid)],
                capture_output=True,
                text=True,
                env=os.environ | {"LC_ALL": "C"},
                timeout=5,
            ).stdout.strip()
        except (OSError, subprocess.SubprocessError):
            out = ""
        token = out or None
    _starts[pid] = (time.monotonic(), token)
    return token


def _same_process(pid: int, recorded: str | None) -> bool:
    """Whether `pid` is alive and, when a start time was recorded, is still that process."""
    if not _alive(pid):
        return False
    if not recorded:
        return True
    current = _start_time(pid)
    return current is None or current == recorded


def _write(path: Path, info: dict) -> None:
    """Write a sidecar or ticket whole: a reader never sees a half-written file."""
    tmp = path.with_name(f".{path.name}.tmp")
    tmp.write_text(json.dumps(info))
    os.replace(tmp, path)


def _live(directory: Path, clean: bool) -> list[dict]:
    """Entries of `directory` whose process is alive, in name order; dead ones are removed.

    An unparsable file older than STALE_FILE_S (a crashed writer) is removed too.
    """
    found: list[dict] = []
    if not directory.is_dir():
        return found
    for entry in sorted(directory.glob("*.json")):
        try:
            info = json.loads(entry.read_text())
            pid = int(info["pid"])
        except (OSError, ValueError, KeyError, TypeError):
            with contextlib.suppress(OSError):
                if clean and time.time() - entry.stat().st_mtime > STALE_FILE_S:
                    entry.unlink()
            continue
        info["_file"] = str(entry)
        if _same_process(pid, info.get("pstart")):
            found.append(info)
        elif clean:
            with contextlib.suppress(OSError):
                entry.unlink()
    return found


def holders(
    path: str | os.PathLike[str] | None = None, clean: bool = True
) -> list[dict]:
    """Live holders from the sidecars; entries of dead processes are removed."""
    return _live(_sidecar_dir(lock_path(path)), clean)


def waiters(
    path: str | os.PathLike[str] | None = None, clean: bool = True
) -> list[dict]:
    """Live queue tickets, first in line first."""
    return _live(_queue_dir(lock_path(path)), clean)


def _describe(infos: list[dict]) -> str:
    if not infos:
        return "none"
    return ", ".join(
        f"{i['mode']} '{i['label']}' pid {i['pid']} lane {i.get('lane', '?')} "
        f"{time.time() - i['start']:.0f}s"
        for i in infos
    )


def _lane() -> str:
    return ROOT.name


class NestedExclusive(RuntimeError):
    """An exclusive acquire inside a held slot: it would wait for its own caller."""


class _Wait:
    """The clock and the once-only notice of one acquire."""

    def __init__(self, mode: str, timeout: float | None, path: Path) -> None:
        self.mode = mode
        self.timeout = timeout
        self.path = path
        self.start = time.monotonic()
        self.announced = False
        self.last_notice = self.start
        self.last_key: int | None = None

    def check(self) -> float:
        now = time.monotonic()
        if self.timeout is not None and now - self.start >= self.timeout:
            raise LockTimeout(f"benchlock: {self.mode} not acquired in {self.timeout}s")
        return now

    def notice_changed(self, key: int, text: str) -> None:
        """Print `text` when `key` (the place in the queue) differs from the last print."""
        if key != self.last_key:
            print(f"benchlock: {text}", file=sys.stderr, flush=True)
            self.announced, self.last_key = True, key

    def notice(self, text: str) -> None:
        """Print `text` once, then again every minute."""
        now = time.monotonic()
        if not self.announced or now - self.last_notice >= 60.0:
            print(f"benchlock: {text}", file=sys.stderr, flush=True)
            self.announced, self.last_notice = True, now


@contextlib.contextmanager
def _mutex(path: Path, wait: _Wait) -> Iterator[None]:
    """The short critical section over the holder and queue files.

    The gate is polled with LOCK_NB: an earlier benchlock keeps it for a whole exclusive
    wait, which must not hang this acquirer past its timeout.
    """
    with open(_gate_path(path), "a+") as gate:
        while True:
            try:
                fcntl.flock(gate, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                wait.check()
                wait.notice(
                    f"waiting for {wait.mode}: the gate file is held by another "
                    f"process (an older benchlock waiting for exclusive?); "
                    f"holders: {_describe(holders(path, clean=False))}"
                )
                time.sleep(POLL_S)
        try:
            yield
        finally:
            fcntl.flock(gate, fcntl.LOCK_UN)


def queue_order(queue: list[dict]) -> list[dict]:
    """The serving order: the merge gate's lane first, everyone else first in, first out.

    The queue arrives in ticket order, and the sort is stable. Only the next free slot
    follows this order; a held slot is never taken back.
    """
    return heavy_admission.gate_first(queue)


def _admissible(mode: str, held: list[dict], queue: list[dict], ticket: str) -> bool:
    """Whether the ticket is first in serving order and the lock has room for its mode.

    The gate's lane may take one slot above the cap (the reserved gate slot), so it never
    waits on lane work; everyone else keeps the cap.
    """
    if mode == heavy_admission.MODE:
        return heavy_admission.admissible(held, queue, ticket)
    held, queue = (
        heavy_admission.without_heavy(held),
        heavy_admission.without_heavy(queue),
    )
    ordered = queue_order(queue)
    if not ordered or Path(ordered[0]["_file"]).name != ticket:
        return False
    if mode == "exclusive":
        return not held
    cap = slots() + (1 if ordered[0].get("gate") else 0)
    shared = [h for h in held if h["mode"] == "shared"]
    return all(h["mode"] != "exclusive" for h in held) and len(shared) < cap


def _emulator_admissible(held: list[dict], queue: list[dict]) -> bool:
    """Whether an emulator task may start: no exclusive holder and none waiting.

    An emulator task takes no counted slot and keeps no queue place; it yields to an
    exclusive acquirer so that a timed run is not starved by a stream of emulator tasks.
    """
    return all(i["mode"] != "exclusive" for i in held + queue)


class Hold:
    def __init__(self, mode: str, label: str) -> None:
        self.mode = mode
        self.label = label
        self.waited = 0.0


@contextlib.contextmanager
def _record_hold(path: Path, h: Hold) -> Iterator[None]:
    """Append one line to the waits file when a hold that took the lock itself ends, also when its body raises.

    Emulator registrations that did not wait write one too; nested holds and BENCHLOCK=0 write none.

    The file is advice for reading how long work waited for the lock: an OSError never fails the hold.
    Over WAITS_MAX_BYTES it is renamed to `<name>.1` first, replacing the older one.
    """
    acquired = time.time()
    began = time.monotonic()
    try:
        yield
    finally:
        record = {
            "at": round(acquired, 1),
            "mode": h.mode,
            "label": h.label,
            "lane": _lane(),
            "waited_s": round(h.waited, 1),
            "held_s": round(time.monotonic() - began, 1),
        }
        target = _waits_path(path)
        try:
            if target.exists() and target.stat().st_size > WAITS_MAX_BYTES:
                os.replace(target, target.with_name(target.name + ".1"))
            fd = os.open(target, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o644)
            try:
                os.write(fd, (json.dumps(record) + "\n").encode())
            finally:
                os.close(fd)
        except OSError:
            pass


# In-process holders: the nested check and the marker in os.environ are one atomic step.
_proc_lock = threading.Lock()
_proc_count = 0
_proc_saved: dict[str, str | None] = {}


def _lock_key(path: Path) -> str:
    return str(path.resolve())


def _outer_holder(path: Path) -> str | None:
    """The live outer holder this process tree exported, as text; None when there is none."""
    if os.environ.get(SLOT_ENV) != "held":
        return None
    if os.environ.get(LOCK_ENV) != _lock_key(path):
        return None
    pid_text, _, recorded = os.environ.get(HOLDER_ENV, "").partition(":")
    try:
        pid = int(pid_text)
    except ValueError:
        return None
    if not _same_process(pid, recorded or None):
        return None
    mine = [h for h in holders(path, clean=False) if h["pid"] == pid]
    return _describe(mine) if mine else f"pid {pid}"


def _count_in(path: Path | None) -> None:
    """Count one in-process holder (the process lock is held); the first one saves the env."""
    global _proc_count
    if _proc_count == 0:
        _proc_saved.update(
            {k: os.environ.get(k) for k in (SLOT_ENV, HOLDER_ENV, LOCK_ENV)}
        )
    if path is not None and _proc_count == 0:  # one marker per process: the first lock
        me = os.getpid()
        start = _start_time(me)
        os.environ[SLOT_ENV] = "held"
        os.environ[LOCK_ENV] = _lock_key(path)
        os.environ[HOLDER_ENV] = f"{me}:{start}" if start else str(me)
    _proc_count += 1


def _enter_nested(path: Path, mode: str, label: str) -> bool:
    """True, counted as an in-process holder, when `mode` is nested under a live holder.

    Raises NestedExclusive for an exclusive request under a live holder.
    """
    with _proc_lock:
        outer = _outer_holder(path)
        if outer is None:
            return False
        if mode == "exclusive":
            raise NestedExclusive(
                f"benchlock: exclusive '{label}' requested inside a held slot "
                f"(outer holder: {outer}). An exclusive hold waits for every holder "
                f"to end, so it would wait for its own caller. Run it outside that "
                f"holder (not under the nx launcher or a shared benchlock run)."
            )
        _count_in(None)
        return True


def _mark(path: Path) -> None:
    """Count the holder that took a slot and export the marker to its children."""
    with _proc_lock:
        _count_in(path)


def _leave() -> None:
    """Under the process lock: drop one in-process holder; the last one clears the marker."""
    global _proc_count
    with _proc_lock:
        _proc_count -= 1
        if _proc_count == 0:
            for k, v in _proc_saved.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v
            _proc_saved.clear()


def _heavy_outer(path: Path) -> bool:
    """Whether a live heavy holder of this lock exported its marker to this process tree."""
    if os.environ.get(HEAVY_HOLDER_ENV) is None:
        return False
    owner, _, rest = os.environ[HEAVY_HOLDER_ENV].partition("|")
    pid_text, _, recorded = rest.partition(":")
    try:
        pid = int(pid_text)
    except ValueError:
        return False
    return owner == _lock_key(path) and _same_process(pid, recorded or None)


@contextlib.contextmanager
def _heavy_marker(path: Path) -> Iterator[None]:
    """Export the heavy marker to the children of a heavy holder; it is not the build marker.

    DIGI_BENCH_SLOT stays untouched, so the builds inside a heavy run still take build slots.
    """
    me = os.getpid()
    start = _start_time(me)
    saved = os.environ.get(HEAVY_HOLDER_ENV)
    os.environ[HEAVY_HOLDER_ENV] = f"{_lock_key(path)}|{me}:{start or ''}"
    try:
        yield
    finally:
        if saved is None:
            os.environ.pop(HEAVY_HOLDER_ENV, None)
        else:
            os.environ[HEAVY_HOLDER_ENV] = saved


@contextlib.contextmanager
def hold(
    mode: str,
    label: str,
    timeout: float | None = None,
    path: str | os.PathLike[str] | None = None,
) -> Iterator[Hold]:
    if mode not in MODES:
        raise ValueError(f"mode must be one of {', '.join(MODES)}, not {mode!r}")
    h = Hold(mode, label)
    if disabled():
        yield h
        return
    lpath = lock_path(path)
    heavy = mode == heavy_admission.MODE
    if heavy and _heavy_outer(lpath):  # a run inside a heavy run takes no second slot
        yield h
        return
    # A shared request under a live holder takes no second slot (but counts as in-process).
    if not heavy and _enter_nested(lpath, mode, label):
        try:
            yield h
        finally:
            _leave()
        return
    wait = _Wait(mode, timeout, lpath)
    lpath.parent.mkdir(parents=True, exist_ok=True)
    sdir, qdir = _sidecar_dir(lpath), _queue_dir(lpath)
    for d in (sdir, qdir):
        d.mkdir(parents=True, exist_ok=True)
    ctr = next(_counter)
    me = os.getpid()
    info = {
        "pid": me,
        "pstart": _start_time(me),
        "mode": mode,
        "label": label,
        "lane": _lane(),
        "gate": qos.is_gate(),
        "start": time.time(),
    }
    flag = fcntl.LOCK_EX if mode == "exclusive" else fcntl.LOCK_SH
    queued = mode != "emulator"
    side = sdir / f"{me}.{ctr}.json"
    ticket = ""
    with open(lpath, "a+") as handle:
        try:
            # Join the queue: the sequence number is past every live ticket.
            # An emulator task keeps no ticket: it only waits for the exclusive holders.
            if queued:
                with _mutex(lpath, wait):
                    seq = max(
                        [
                            int(Path(t["_file"]).name.split(".")[0])
                            for t in waiters(lpath)
                        ]
                        + [0]
                    )
                    ticket = f"{max(seq + 1, time.time_ns()):020d}.{me}.{ctr}.json"
                    _write(qdir / ticket, info)
            while True:
                flock_busy = False
                with _mutex(lpath, wait):
                    held = holders(lpath)
                    queue = waiters(lpath)
                    if (
                        _admissible(mode, held, queue, ticket)
                        if queued
                        else _emulator_admissible(held, queue)
                    ):
                        # Also take the earlier protocol's lock, so its holders and
                        # this one exclude each other.
                        try:
                            if not heavy:
                                fcntl.flock(handle, flag | fcntl.LOCK_NB)
                        except BlockingIOError:
                            flock_busy = True
                        else:
                            _write(side, info | {"start": time.time()})
                            if ticket:
                                (qdir / ticket).unlink()
                            break
                wait.check()
                cap = {
                    "shared": slots(),
                    "exclusive": 1,
                    "emulator": 0,
                    "heavy": heavy_admission.slots(),
                }[mode]
                tail = (
                    "; the lock file is held by an older benchlock process"
                    if flock_busy
                    else ""
                )
                if heavy:
                    n = heavy_admission.ahead(held, queue, ticket)
                    wait.notice_changed(n, f"waiting for a heavy-run slot ({n} ahead)")
                    time.sleep(POLL_S)
                    continue
                if queued:
                    place = next(
                        (
                            k
                            for k, t in enumerate(queue_order(queue), 1)
                            if Path(t["_file"]).name == ticket
                        ),
                        1,
                    )
                    text = (
                        f"waiting for {mode} ({len(held)} of {cap} held, place {place} "
                        f"in queue{tail}; holders: {_describe(held)})"
                    )
                else:
                    text = (
                        f"emulator task waits for exclusive holders "
                        f"({_describe([i for i in held + queue if i['mode'] == 'exclusive'])})"
                    )
                wait.notice(text)
                time.sleep(POLL_S)
        except BaseException:
            if ticket:
                with contextlib.suppress(OSError):
                    (qdir / ticket).unlink()
            raise
        h.waited = time.monotonic() - wait.start
        if wait.announced:
            print(
                f"benchlock: acquired {mode} '{label}' after {h.waited:.1f}s",
                file=sys.stderr,
                flush=True,
            )
        if heavy:
            with _heavy_marker(lpath):
                try:
                    with _record_hold(lpath, h):
                        yield h
                finally:
                    with contextlib.suppress(OSError):
                        side.unlink()
            return
        _mark(lpath)
        try:
            with _record_hold(lpath, h):
                yield h
        finally:
            _leave()
            with contextlib.suppress(OSError):
                side.unlink()
            fcntl.flock(handle, fcntl.LOCK_UN)


def cmd_status(args: argparse.Namespace) -> int:
    if disabled():
        print("benchlock: disabled (BENCHLOCK=0)")
    infos = holders()
    if not infos:
        print("benchlock: free")
    else:
        shared = sum(1 for i in infos if i["mode"] == "shared")
        heavy = len(heavy_admission.heavy_only(infos))
        print(
            f"benchlock: {len(infos)} held, {shared} of {slots()} shared slots, "
            f"{heavy} of {heavy_admission.slots()} heavy-run slots"
        )
    for i in infos:
        print(
            f"{i['mode']:9} pid {i['pid']:<7} {time.time() - i['start']:6.0f}s  "
            f"{i.get('lane', '?'):12} {i['label']}{GATE_MARK if i.get('gate') else ''}"
        )
    for place, i in enumerate(queue_order(waiters()), 1):
        print(
            f"waiting {place:<2} pid {i['pid']:<7} {i['mode']:9} {i['label']}"
            f"{GATE_MARK if i.get('gate') else ''}"
        )
    return 0


def cmd_run(args: argparse.Namespace) -> int:
    command = args.command
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        print("benchlock run: no command", file=sys.stderr)
        return 2
    mode = (
        "exclusive"
        if args.exclusive
        else "emulator"
        if args.emulator
        else heavy_admission.MODE
        if args.heavy
        else "shared"
    )
    child: subprocess.Popen | None = None

    def forward(signum: int, _frame: object) -> None:
        # The command runs in its own process group; the whole group gets the signal, so the
        # hold lasts exactly as long as the work does. Before the command starts nothing runs.
        if child is None:
            raise SystemExit(128 + signum)
        with contextlib.suppress(OSError):
            if os.name == "nt":
                child.send_signal(signum)
            else:
                os.killpg(child.pid, signum)

    for name in ("SIGTERM", "SIGINT", "SIGHUP"):
        if hasattr(signal, name):
            signal.signal(getattr(signal, name), forward)
    with hold(mode, args.label or " ".join(command)[:60], timeout=args.timeout):
        child = subprocess.Popen(command, start_new_session=os.name != "nt")
        code = child.wait()
        return code if code >= 0 else 128 - code


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("status", help="list live holders").set_defaults(func=cmd_status)
    run = sub.add_parser("run", help="run a command under the lock")
    group = run.add_mutually_exclusive_group(required=True)
    group.add_argument("--shared", action="store_true")
    group.add_argument("--exclusive", action="store_true")
    group.add_argument("--emulator", action="store_true")
    group.add_argument("--heavy", action="store_true")
    run.add_argument("--label", default="")
    run.add_argument("--timeout", type=float, default=None)
    run.add_argument("command", nargs=argparse.REMAINDER)
    run.set_defaults(func=cmd_run)
    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
