"""size_cap: evict the least recently used entries of a directory down to a byte cap.

An entry is a file or a directory directly under the store (`pattern` and `dirs_only` narrow it). Its size is the
allocated bytes (st_blocks, so a sparse card counts what it occupies; `apparent` counts st_size instead); its age is the newest mtime in it, so a use that touches the entry (or a
write inside it) keeps it. Entries newer than the grace period and the entries named in `keep` stay even when the
store is over the cap, so a concurrent run is safe. Entries that vanish during the scan or the removal are ignored.
"""

from __future__ import annotations

import contextlib
import os
import shutil
import sys
import time
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Entry:
    path: Path
    mtime: float
    size: int


def cap_bytes(env: str, default_gb: float) -> int:
    """The cap in bytes from the environment variable ENV in GB (0: no cap, returned as 0). A value that is not a
    number or is negative gets one warning on stderr and the default."""
    raw = os.environ.get(env)
    if raw:
        try:
            gb = float(raw)
            if gb >= 0 and gb == gb:
                return int(gb * (1 << 30))
        except ValueError:
            pass
        print(f"{env}={raw!r} is not a size in GB; using {default_gb}", file=sys.stderr)
    return int(float(default_gb) * (1 << 30))


def _size(st: os.stat_result, apparent: bool) -> int:
    return st.st_size if apparent else st.st_blocks * 512


def scan(
    store: Path,
    pattern: str = "*",
    dirs_only: bool = False,
    apparent: bool = False,
    flat: bool = False,
) -> list[Entry]:
    """The entries directly under STORE that match PATTERN; those that vanish while scanned are left out. With
    FLAT an entry's size and mtime come from its direct children only (stat, links followed; the directory's own
    size is not counted), and names starting with a dot are listed too."""
    try:
        children = list(store.glob(pattern))
    except OSError:
        return []
    found: list[Entry] = []
    for child in children:
        if child.name.startswith(".") and not flat:
            continue  # a temporary another process is writing
        try:
            if flat:
                if not child.is_dir():
                    continue
                mtime, size = child.stat().st_mtime, 0
                for f in child.iterdir():
                    st = f.stat()
                    mtime = max(mtime, st.st_mtime)
                    size += _size(st, apparent)
                found.append(Entry(child, mtime, size))
                continue
            if dirs_only and (child.is_symlink() or not child.is_dir()):
                continue
            st = child.lstat()
            mtime, size = st.st_mtime, _size(st, apparent)
            if child.is_dir() and not child.is_symlink():
                for dirpath, _dirs, files in os.walk(child):
                    for name in files:
                        f = os.lstat(os.path.join(dirpath, name))
                        mtime = max(mtime, f.st_mtime)
                        size += _size(f, apparent)
        except OSError:
            continue
        found.append(Entry(child, mtime, size))
    return found


def victims(
    entries: list[Entry],
    max_bytes: int,
    grace_s: float = 0,
    keep: frozenset[Path] = frozenset(),
    now: float | None = None,
) -> list[Entry]:
    """The entries to remove, least recently used first, until the rest fits MAX_BYTES (0: no cap)."""
    if max_bytes <= 0:
        return []
    now = time.time() if now is None else now
    total = sum(e.size for e in entries)
    chosen: list[Entry] = []
    for e in sorted(entries, key=lambda e: (e.mtime, str(e.path))):
        if total <= max_bytes:
            break
        if e.path in keep or now - e.mtime < grace_s:
            continue
        chosen.append(e)
        total -= e.size
    return chosen


def evict(
    store: Path,
    max_bytes: int,
    grace_s: float = 0,
    keep: frozenset[Path] = frozenset(),
    now: float | None = None,
    dry_run: bool = False,
    pattern: str = "*",
    dirs_only: bool = False,
    apparent: bool = False,
    flat: bool = False,
) -> list[Entry]:
    """Remove the victims of STORE (nothing when DRY_RUN); returns them."""
    chosen = victims(
        scan(store, pattern, dirs_only, apparent, flat), max_bytes, grace_s, keep, now
    )
    if not dry_run:
        for e in chosen:
            if e.path.is_dir() and not e.path.is_symlink():
                shutil.rmtree(e.path, ignore_errors=True)
            else:
                with contextlib.suppress(OSError):
                    e.path.unlink()
    return chosen
