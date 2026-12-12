"""Remove old device-test run directories from the temp dir (dry run unless --yes).

    uv run python -m tools.devtools.clean_runs [--hours 24] [--runs-days N] [--yes]

Only directories directly under the temp dir whose name starts with `digi-` and whose mtime is older than
`--hours` are candidates. A directory is skipped when a running `digi-emud`, node or python process names it in its
command line or has it as working directory. With `--runs-days N` the dated run directories (`YYYYMMDD-...`, one or two
levels below `out/runs` and `out/native/runs`) not modified for N days are candidates too (off by default), and so is
undated tool output of `out/runs/patchkit`: `run-devreload-*` directories and `cells/*` files not modified for N days
(`samples/` stays). Dead-process directories of `out/runs/.cache/images` (a day old) go with it. Nothing is killed: orphan `digi-emud` processes (parent PID 1) are
only listed, so the user can decide.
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

PREFIX = "digi-"
ROOT = Path(__file__).resolve().parents[2]
RUN_STORES = (Path("out") / "runs", Path("out") / "native" / "runs")
DATED = re.compile(r"^\d{8}(-|$)")
PATCHKIT = Path("out") / "runs" / "patchkit"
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


def evidence_problem(
    procs: list[Proc], cwds_ok: bool, own_pid: int | None = None
) -> str | None:
    """Why the process list cannot prove that nothing uses a directory, or None. A list without this very process
    (a python process) or without any relevant process is not a real listing, and a failed working-directory lookup
    leaves relative arguments unresolved."""
    own_pid = os.getpid() if own_pid is None else own_pid
    if not procs:
        return "ps returned no processes"
    if not any(p.pid == own_pid for p in procs) and not any(
        _is_relevant(p.args) for p in procs
    ):
        return "ps listed no node, python or emulator process (not even this one)"
    if not cwds_ok:
        return "lsof could not read the working directories"
    return None


def list_procs() -> tuple[list[Proc], str | None]:
    """The processes with their working directories, and the problem that makes the list incomplete, if any."""
    out = _run(["ps", "-axo", "pid=,ppid=,etime=,args="])
    if out is None:
        return [], "ps failed or printed nothing"
    procs = parse_ps(out)
    relevant = [p.pid for p in procs if _is_relevant(p.args)]
    cwd_out = _run(
        ["lsof", "-a", "-d", "cwd", "-Fpn", "-p", ",".join(map(str, relevant))]
    )
    cwds = parse_lsof(cwd_out) if cwd_out else {}
    procs = [Proc(p.pid, p.ppid, p.age_s, p.args, cwds.get(p.pid, "")) for p in procs]
    return procs, evidence_problem(procs, cwd_out is not None)


def _within(candidate: str, entry: str) -> bool:
    """CANDIDATE, after resolving symlinks, is ENTRY (already resolved) or lies under it."""
    real = os.path.realpath(candidate)
    return real == entry or real.startswith(entry + os.sep)


def _names_entry(token: str, entry: Path) -> bool:
    """Fail-safe match of a relative TOKEN of a process with an unknown working directory: it ends in the entry's
    name or in a path suffix of the entry."""
    parts = [x for x in token.split(os.sep) if x not in ("", ".")]
    return bool(parts) and parts[-1] == entry.name


def uses(entry: Path, args: str, cwd: str) -> bool:
    """A process with command line ARGS and working directory CWD uses ENTRY when its cwd or any path-like token
    of its arguments (`--dir=X` counts as X), resolved through symlinks, is the entry or lies under it. A relative
    token is resolved against the process's CWD (a lane's `out` symlink then leads to the entry); with an unknown
    CWD a relative token that names the entry's basename counts."""
    real = os.path.realpath(entry)
    if cwd and _within(cwd, real):
        return True
    for token in re.split(r"[\s=]+", args):
        if os.sep not in token:
            continue
        if os.path.isabs(token):
            if _within(token, real):
                return True
        elif cwd:
            if _within(os.path.join(cwd, token), real):
                return True
        elif _names_entry(token, Path(real)) or _within(token, real):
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
        if now - entry.stat().st_mtime < hours * 3600:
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
            if now - entry.stat().st_mtime < days * 86400:
                continue
            if in_use(real, procs) or in_use(entry, procs):
                continue
            found.append(real)
    return sorted(found)


def _newest_mtime(path: Path) -> float:
    """The directory's mtime or that of its direct children, whichever is newer (a kept daemon writes into the directory)."""
    newest = path.stat().st_mtime
    for child in path.iterdir():
        with contextlib.suppress(OSError):
            newest = max(newest, child.lstat().st_mtime)
    return newest


def patchkit_output(
    store: Path, days: float, procs: list[Proc], now: float | None = None
) -> list[Path]:
    """Undated tool output of the patchkit run store that is older than `days` and not in use: the kept
    `run-devreload-*` directories and the files of `cells/`. `samples/` and `.cache` are never listed."""
    now = time.time() if now is None else now
    limit = days * 86400
    found: list[Path] = []
    for entry in sorted(store.glob("run-devreload-*")):
        with contextlib.suppress(OSError):
            if entry.is_symlink() or not entry.is_dir():
                continue
            if now - _newest_mtime(entry) < limit or in_use(entry.resolve(), procs):
                continue
            found.append(entry)
    for entry in sorted((store / "cells").glob("*")):
        with contextlib.suppress(OSError):
            if entry.is_symlink() or not entry.is_file():
                continue
            if now - entry.stat().st_mtime >= limit:
                found.append(entry)
    return found


def orphans(procs: list[Proc]) -> list[Proc]:
    return [p for p in procs if p.ppid == 1 and "digi-emud" in p.args]


def tree_bytes(path: Path) -> int:
    """Allocated bytes as `du` counts them: st_blocks * 512 of the entry, every directory below it and every file
    or symlink (lstat, links not followed); APFS clones count as their full size."""
    total = 0
    with contextlib.suppress(OSError):
        total += path.lstat().st_blocks * 512
    if path.is_symlink() or not path.is_dir():
        return total
    for dirpath, dirs, files in os.walk(path):
        for name in dirs + files:
            with contextlib.suppress(OSError):
                total += os.lstat(os.path.join(dirpath, name)).st_blocks * 512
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

    procs, problem = list_procs()
    if problem:
        print(f"clean_runs: process evidence incomplete: {problem}", file=sys.stderr)
        if args.yes:
            print("clean_runs: refusing to delete; nothing removed", file=sys.stderr)
            return 2
        print("clean_runs: listing only (cannot tell what is in use)", file=sys.stderr)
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
            sizes[name] += size
            count += 1
            if args.yes:
                if path.is_dir() and not path.is_symlink():
                    shutil.rmtree(path, ignore_errors=True)
                else:
                    path.unlink(missing_ok=True)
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
