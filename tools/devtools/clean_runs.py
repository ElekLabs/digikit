"""Remove old device-test run directories from the temp dir (dry run unless --yes).

    uv run python -m tools.devtools.clean_runs [--hours 24] [--runs-days N] [--yes]

The guarantee is age: an entry is deleted only when the newest mtime anywhere inside it (files and directories,
symlinks not followed) is older than the limit. Candidates are the directories directly under the temp dir whose name
starts with `digi-` (limit `--hours`), and with `--runs-days N` the dated run directories (`YYYYMMDD-...`, one or two
levels below `out/runs` and `out/native/runs`), the `run-devreload-*` directories, `cells/*` files and
`card-content/*` entries of `out/runs/patchkit` (`samples/` stays), all with limit N days. Dead-process directories of `out/runs/.cache/images`
go once the pid is gone and nothing in them changed for a day.

A scan of running node, python and emulator processes (command line and working directory) is a best-effort extra:
a process that names an entry skips it. It is not complete, so `--yes` refuses (exit 2) only when `ps` shows nothing
at all. Nothing is killed: orphan `digi-emud` processes (parent PID 1) are only listed.
"""

from __future__ import annotations

import argparse
import contextlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

from tools.devtools import pid_dirs
from tools.devtools.newest_mtime import newest_mtime

PREFIX = "digi-"
ROOT = Path(__file__).resolve().parents[2]
RUN_STORES = (Path("out") / "runs", Path("out") / "native" / "runs")
DATED = re.compile(r"^\d{8}(-|$)")
PATCHKIT = Path("out") / "runs" / "patchkit"
CARD_CONTENT = "card-content"
IMAGES = Path("out") / "runs" / ".cache" / "images"


@dataclass(frozen=True)
class Proc:
    pid: int
    ppid: int
    age_s: int
    args: str
    cwd: str = ""


def _etime_seconds(text: str) -> int:
    """`ps` etime: [[dd-]hh:]mm:ss."""
    days, _, rest = text.rpartition("-")
    parts = [int(p) for p in rest.split(":")]
    while len(parts) < 3:
        parts.insert(0, 0)
    h, m, s = parts
    return (int(days or 0) * 24 + h) * 3600 + m * 60 + s


RELEVANT = re.compile(
    r"^(node|python[\d.]*|digi-[\w.-]+|coupled-run|patchkit|digikit[\w-]*)$",
    re.IGNORECASE,
)


def _is_relevant(args: str) -> bool:
    """A process that can hold paths under out/: node, python, the emulator hosts (digi-emud, digi-coupled,
    digi-control, coupled-run), the patchkit binary and the app, matched on the executable's basename."""
    first = args.split(None, 1)[0] if args.strip() else ""
    return RELEVANT.match(os.path.basename(first)) is not None


def _run(cmd: list[str]) -> str | None:
    """Stdout of CMD, or None when it cannot run, fails or prints nothing."""
    try:
        done = subprocess.run(cmd, capture_output=True, text=True, check=False)
    except OSError:
        return None
    return done.stdout if done.returncode == 0 and done.stdout.strip() else None


def parse_ps(out: str) -> list[Proc]:
    procs: list[Proc] = []
    for line in out.splitlines():
        fields = line.split(None, 3)
        if len(fields) < 4:
            continue
        try:
            procs.append(
                Proc(
                    int(fields[0]), int(fields[1]), _etime_seconds(fields[2]), fields[3]
                )
            )
        except ValueError:
            continue
    return procs


def parse_lsof(out: str) -> dict[int, str]:
    cwds: dict[int, str] = {}
    pid = 0
    for line in out.splitlines():
        if line.startswith("p") and line[1:].isdigit():
            pid = int(line[1:])
        elif line.startswith("n") and pid:
            cwds[pid] = line[1:]
    return cwds


def list_procs() -> list[Proc]:
    """The processes with their working directories. A failed `ps` gives []; pids `lsof` cannot read keep cwd ""."""
    out = _run(["ps", "-axo", "pid=,ppid=,etime=,args="])
    procs = parse_ps(out) if out else []
    relevant = [p.pid for p in procs if _is_relevant(p.args)]
    cwd_out = _run(
        ["lsof", "-a", "-d", "cwd", "-Fpn", "-p", ",".join(map(str, relevant))]
    )
    cwds = parse_lsof(cwd_out) if cwd_out else {}
    return [Proc(p.pid, p.ppid, p.age_s, p.args, cwds.get(p.pid, "")) for p in procs]


def _within(candidate: str, entry: str) -> bool:
    """CANDIDATE, after resolving symlinks, is ENTRY (already resolved) or lies under it."""
    real = os.path.realpath(candidate)
    return real == entry or real.startswith(entry + os.sep)


def uses(entry: Path, args: str, cwd: str) -> bool:
    """A process with command line ARGS and working directory CWD uses ENTRY when its cwd or any path-like token
    of its arguments (`--dir=X` counts as X), resolved through symlinks, is the entry or lies under it. A relative
    token is resolved against the process's CWD (a lane's `out` symlink then leads to the entry); with an unknown
    CWD only absolute tokens count."""
    real = os.path.realpath(entry)
    if cwd and _within(cwd, real):
        return True
    for token in re.split(r"[\s=]+", args):
        if os.sep not in token:
            continue
        if os.path.isabs(token):
            if _within(token, real):
                return True
        elif cwd and _within(os.path.join(cwd, token), real):
            return True
    return False


def in_use(path: Path, procs: list[Proc]) -> bool:
    """A digi-emud, node or python process uses the directory (see `uses`)."""
    return any(_is_relevant(p.args) and uses(path, p.args, p.cwd) for p in procs)


def candidates(
    root: Path, hours: float, procs: list[Proc], now: float | None = None
) -> list[Path]:
    """Directories that may be removed. Anything that resolves outside `root` is refused."""
    now = time.time() if now is None else now
    real_root = root.resolve()
    found: list[Path] = []
    for entry in sorted(root.iterdir()):
        if (
            not entry.name.startswith(PREFIX)
            or entry.is_symlink()
            or not entry.is_dir()
        ):
            continue
        real = entry.resolve()
        if real.parent != real_root:
            continue
        if _newer_than(entry, hours * 3600, now):
            continue
        if in_use(real, procs) or in_use(entry, procs):
            continue
        found.append(real)
    return found


def dated_run_dirs(
    store: Path, days: float, procs: list[Proc], now: float | None = None
) -> list[Path]:
    """Dated run directories (`YYYYMMDD-...`) one or two levels below `store` that are older than `days` and not in use.
    Symlinks and anything that resolves outside `store` are refused."""
    now = time.time() if now is None else now
    if not store.is_dir():
        return []
    real_store = store.resolve()
    found: list[Path] = []
    stack = [(store, 0)]
    while stack:
        parent, depth = stack.pop()
        for entry in sorted(parent.iterdir()):
            if entry.is_symlink() or not entry.is_dir():
                continue
            if not DATED.match(entry.name):
                if depth == 0:
                    stack.append((entry, 1))
                continue
            real = entry.resolve()
            if real_store not in real.parents:
                continue
            if _newer_than(entry, days * 86400, now):
                continue
            if in_use(real, procs) or in_use(entry, procs):
                continue
            found.append(real)
    return sorted(found)


def _newer_than(path: Path, limit_s: float, now: float) -> bool:
    """Something in PATH changed within LIMIT_S (an unreadable PATH counts as new: it is kept)."""
    try:
        return now - newest_mtime(path) < limit_s
    except OSError:
        return True


def patchkit_output(
    store: Path, days: float, procs: list[Proc], now: float | None = None
) -> list[Path]:
    """Undated tool output of the patchkit run store that is older than `days` and not in use: the kept
    `run-devreload-*` directories, the files of `cells/` and the card folders and images of `card-content/` (their
    mtime is their last use, `tools.emulator.card_check.publish`). `samples/` and `.cache` are never listed."""
    now = time.time() if now is None else now
    limit = days * 86400
    found: list[Path] = []
    for entry in sorted(store.glob("run-devreload-*")):
        with contextlib.suppress(OSError):
            if entry.is_symlink() or not entry.is_dir():
                continue
            if _newer_than(entry, limit, now) or in_use(entry.resolve(), procs):
                continue
            found.append(entry)
    for entry in sorted((store / "cells").glob("*")):
        with contextlib.suppress(OSError):
            if entry.is_symlink() or not entry.is_file():
                continue
            if not _newer_than(entry, limit, now):
                found.append(entry)
    for entry in sorted((store / CARD_CONTENT).glob("*")):
        with contextlib.suppress(OSError):
            if entry.is_symlink() or _newer_than(entry, limit, now):
                continue
            if not in_use(entry.resolve(), procs):
                found.append(entry)
    return found


def remove(path: Path, days: float, now: float | None = None) -> bool:
    """Delete the listed PATH; False when it stays. A card entry is used by its name, and `publish` takes whatever has
    that name, so it first leaves the name in one step (a dot name, which no user asks for) and is deleted there. It
    stays when it was used after the listing. A dot name that a failed delete or a dead build left ages like any entry."""
    if path.parent.name == CARD_CONTENT and not path.name.startswith("."):
        now = time.time() if now is None else now
        gone = path.with_name(f".{path.name}.{os.getpid()}.dead")
        try:
            if _newer_than(path, days * 86400, now):
                return False
            os.rename(path, gone)
        except OSError:
            return False
        path = gone
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path, ignore_errors=True)
    else:
        path.unlink(missing_ok=True)
    return True


def orphans(procs: list[Proc]) -> list[Proc]:
    return [p for p in procs if p.ppid == 1 and "digi-emud" in p.args]


def tree_bytes(path: Path) -> int:
    """Allocated bytes as `du` counts them: st_blocks * 512 of the entry, every directory and file below it (lstat,
    links not followed), each inode once so hardlinks are not counted twice."""
    seen: set[tuple[int, int]] = set()
    total = 0

    def add(p: str) -> None:
        nonlocal total
        with contextlib.suppress(OSError):
            st = os.lstat(p)
            if (st.st_dev, st.st_ino) not in seen:
                seen.add((st.st_dev, st.st_ino))
                total += st.st_blocks * 512

    add(str(path))
    if path.is_symlink() or not path.is_dir():
        return total
    for dirpath, dirs, files in os.walk(path):
        for name in dirs + files:
            add(os.path.join(dirpath, name))
    return total


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument(
        "--hours", type=float, default=24, help="minimum age by mtime (default 24)"
    )
    ap.add_argument(
        "--runs-days",
        type=float,
        default=None,
        help="also remove dated run dirs of out/runs and out/native/runs, run-devreload-* dirs and cells/* of out/runs/patchkit older than this many days (default: off)",
    )
    ap.add_argument("--yes", action="store_true", help="delete; without it only list")
    ap.add_argument(
        "--root", type=Path, default=Path(tempfile.gettempdir()), help=argparse.SUPPRESS
    )
    args = ap.parse_args(argv)

    procs = list_procs()
    if not any(p.pid == os.getpid() for p in procs):
        print("clean_runs: ps listed no processes (not even this one)", file=sys.stderr)
        if args.yes:
            print("clean_runs: refusing to delete; nothing removed", file=sys.stderr)
            return 2
    groups: dict[str, list[Path]] = {
        "temp dirs": candidates(args.root, args.hours, procs)
    }
    if args.runs_days is not None:
        for store in RUN_STORES:
            groups[f"{store} dated runs"] = dated_run_dirs(
                ROOT / store, args.runs_days, procs
            )
        groups["patchkit output"] = patchkit_output(
            ROOT / PATCHKIT, args.runs_days, procs
        )
        groups["dead-pid images"] = pid_dirs.dead_dirs(ROOT / IMAGES)
    verb = "removed" if args.yes else "would remove"
    sizes: dict[str, int] = {}
    count = 0
    for name, paths in groups.items():
        sizes[name] = 0
        for path in paths:
            size = tree_bytes(path)
            # only the patchkit group holds card entries, and it exists only with --runs-days
            if args.yes and not remove(path, args.runs_days or 0):
                continue
            sizes[name] += size
            count += 1
            print(f"{verb} {path} ({size / 1e9:.3f} GB allocated)")
    for name, paths in groups.items():
        print(f"  {name}: {len(paths)} entries, {sizes[name] / 1e9:.3f} GB")
    print(
        f"{count} entries, {sum(sizes.values()) / 1e9:.3f} GB allocated"
        + ("" if args.yes else " (dry run; --yes deletes)")
    )

    for p in orphans(procs):
        run_dir = next((w for w in p.args.split() if w.startswith(str(args.root))), "?")
        print(
            f"orphan digi-emud pid {p.pid} age {p.age_s // 3600} h {p.age_s % 3600 // 60} min run dir {run_dir} (not killed)"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
