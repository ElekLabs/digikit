"""Slot lock for builds and timed runs (out/.benchlock).

Heavy work (cargo builds, nx device runs) holds one of N shared slots: at most N at once
machine-wide (N = DIGI_BENCH_SLOTS, default DEFAULT_SLOTS). Timed runs hold the lock
exclusive: they wait until no slot is held. Waiters queue FIFO across processes, so an
exclusive waiter at the head blocks every shared acquirer behind it (writer preference).

A holder exports DIGI_BENCH_SLOT=held and DIGI_BENCH_HOLDER=<pid> to its children (and
this process): a nested shared acquisition under a live holder takes no second slot, since
N gates that each hold one slot and wait for another would deadlock.

State lives in files beside the lock path, all changed under a short flock on
`<lock>.gate`: a holder sidecar `<lock>.d/<pid>.<n>.json` and a queue ticket
`<lock>.q/<seq>.<pid>.<n>.json`. A holder or waiter whose pid is dead is dropped by the
next acquirer or by `status`, so a killed process never leaks a slot.

    with benchlock.hold("exclusive", "pgo bench") as h: ...
    uv run python -m tools.devtools.benchlock status
    uv run python -m tools.devtools.benchlock run --shared --label build -- cargo build

Env: BENCHLOCK=0 disables (no-op); BENCHLOCK_PATH overrides the lock file;
DIGI_BENCH_SLOTS sets the shared slot count.
"""

from __future__ import annotations

import argparse
import contextlib
import itertools
import json
import os
import subprocess
import sys
import time
from collections.abc import Iterator
from pathlib import Path

from tools.devtools import portable_flock as fcntl

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_PATH = ROOT / "out" / ".benchlock"
POLL_S = 0.05
DEFAULT_SLOTS = 4
SLOTS_ENV = "DIGI_BENCH_SLOTS"
SLOT_ENV = "DIGI_BENCH_SLOT"
HOLDER_ENV = "DIGI_BENCH_HOLDER"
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


def _live(directory: Path, clean: bool) -> list[dict]:
    """Entries of `directory` whose pid is alive, in name order; dead ones are removed."""
    found: list[dict] = []
    if not directory.is_dir():
        return found
    for entry in sorted(directory.glob("*.json")):
        try:
            info = json.loads(entry.read_text())
            pid = int(info["pid"])
        except (OSError, ValueError, KeyError):
            continue
        info["_file"] = str(entry)
        if _alive(pid):
            found.append(info)
        elif clean:
            with contextlib.suppress(OSError):
                entry.unlink()
    return found


def holders(
    path: str | os.PathLike[str] | None = None, clean: bool = True
) -> list[dict]:
    """Live holders from the sidecars; entries of dead pids are removed."""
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


@contextlib.contextmanager
def _mutex(path: Path) -> Iterator[None]:
    """The short critical section over the holder and queue files."""
    with open(_gate_path(path), "a+") as gate:
        fcntl.flock(gate, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(gate, fcntl.LOCK_UN)


def _admissible(mode: str, held: list[dict], queue: list[dict], ticket: str) -> bool:
    """Whether the ticket is at the head of the queue and the lock has room for its mode."""
    if not queue or Path(queue[0]["_file"]).name != ticket:
        return False
    if mode == "exclusive":
        return not held
    return all(h["mode"] != "exclusive" for h in held) and len(held) < slots()


class Hold:
    def __init__(self, mode: str, label: str) -> None:
        self.mode = mode
        self.label = label
        self.waited = 0.0


def _nested(mode: str) -> bool:
    """A shared request under a live holder of this process tree takes no second slot."""
    if mode != "shared" or os.environ.get(SLOT_ENV) != "held":
        return False
    try:
        return _alive(int(os.environ[HOLDER_ENV]))
    except (KeyError, ValueError):
        return False


@contextlib.contextmanager
def hold(
    mode: str,
    label: str,
    timeout: float | None = None,
    path: str | os.PathLike[str] | None = None,
) -> Iterator[Hold]:
    if mode not in ("shared", "exclusive"):
        raise ValueError(f"mode must be shared or exclusive, not {mode!r}")
    h = Hold(mode, label)
    if disabled() or _nested(mode):
        yield h
        return
    lpath = lock_path(path)
    sdir, qdir = _sidecar_dir(lpath), _queue_dir(lpath)
    for d in (sdir, qdir):
        d.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    n = next(_counter)
    info = {
        "pid": os.getpid(),
        "mode": mode,
        "label": label,
        "lane": _lane(),
        "start": time.time(),
    }

    # Join the queue: the sequence number is past every live ticket.
    with _mutex(lpath):
        seq = max(
            [int(Path(t["_file"]).name.split(".")[0]) for t in waiters(lpath)] + [0]
        )
        seq = max(seq + 1, time.time_ns())
        ticket = f"{seq:020d}.{os.getpid()}.{n}.json"
        (qdir / ticket).write_text(json.dumps(info))
    side = sdir / f"{os.getpid()}.{n}.json"
    announced = False
    last_notice = start
    try:
        while True:
            with _mutex(lpath):
                held = holders(lpath)
                queue = waiters(lpath)
                if _admissible(mode, held, queue, ticket):
                    side.write_text(json.dumps(info | {"start": time.time()}))
                    (qdir / ticket).unlink()
                    break
            now = time.monotonic()
            if not announced or now - last_notice >= 60.0:
                place = next(
                    (
                        k
                        for k, t in enumerate(queue, 1)
                        if Path(t["_file"]).name == ticket
                    ),
                    1,
                )
                print(
                    f"benchlock: waiting for {mode} ({len(held)} of "
                    f"{slots() if mode == 'shared' else 1} held, place {place} in queue; "
                    f"holders: {_describe(held)})",
                    file=sys.stderr,
                    flush=True,
                )
                announced, last_notice = True, now
            if timeout is not None and now - start >= timeout:
                raise LockTimeout(f"benchlock: {mode} not acquired in {timeout}s")
            time.sleep(POLL_S)
    except BaseException:
        with contextlib.suppress(OSError):
            (qdir / ticket).unlink()
        raise
    h.waited = time.monotonic() - start
    if announced:
        print(
            f"benchlock: acquired {mode} '{label}' after {h.waited:.1f}s",
            file=sys.stderr,
            flush=True,
        )
    saved = {k: os.environ.get(k) for k in (SLOT_ENV, HOLDER_ENV)}
    os.environ[SLOT_ENV], os.environ[HOLDER_ENV] = "held", str(os.getpid())
    try:
        yield h
    finally:
        for k, v in saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        with contextlib.suppress(OSError):
            side.unlink()


def cmd_status(args: argparse.Namespace) -> int:
    if disabled():
        print("benchlock: disabled (BENCHLOCK=0)")
    infos = holders()
    if not infos:
        print("benchlock: free")
    else:
        print(f"benchlock: {len(infos)} held of {slots()} shared slots")
    for i in infos:
        print(
            f"{i['mode']:9} pid {i['pid']:<7} {time.time() - i['start']:6.0f}s  "
            f"{i.get('lane', '?'):12} {i['label']}"
        )
    for place, i in enumerate(waiters(), 1):
        print(f"waiting {place:<2} pid {i['pid']:<7} {i['mode']:9} {i['label']}")
    return 0


def cmd_run(args: argparse.Namespace) -> int:
    command = args.command
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        print("benchlock run: no command", file=sys.stderr)
        return 2
    mode = "exclusive" if args.exclusive else "shared"
    with hold(mode, args.label or " ".join(command)[:60], timeout=args.timeout):
        return subprocess.run(command).returncode


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    sub.add_parser("status", help="list live holders").set_defaults(func=cmd_status)
    run = sub.add_parser("run", help="run a command under the lock")
    group = run.add_mutually_exclusive_group(required=True)
    group.add_argument("--shared", action="store_true")
    group.add_argument("--exclusive", action="store_true")
    run.add_argument("--label", default="")
    run.add_argument("--timeout", type=float, default=None)
    run.add_argument("command", nargs=argparse.REMAINDER)
    run.set_defaults(func=cmd_run)
    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    raise SystemExit(main())
