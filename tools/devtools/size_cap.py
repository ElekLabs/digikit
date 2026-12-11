"""size_cap: evict the least recently used entries of a directory down to a byte cap.

An entry is a file or a directory directly under the store. Its size is the allocated bytes (st_blocks, so a
sparse card counts what it occupies); its age is the newest mtime in it, so a use that touches the entry (or a
write inside it) keeps it. Entries newer than the grace period and the entries named in `keep` stay even when the
store is over the cap, so a concurrent run is safe. Entries that vanish during the scan or the removal are ignored.
"""

from __future__ import annotations

import contextlib
import os
import shutil
import time
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Entry:
    path: Path
    mtime: float
    size: int


def cap_bytes(env: str, default_gb: float) -> int:
    """The cap in bytes from the environment variable ENV in GB (0: no cap, returned as 0)."""
    return int(float(os.environ.get(env) or default_gb) * (1 << 30))


def scan(store: Path) -> list[Entry]:
    """The entries directly under STORE; those that vanish while scanned are left out."""
    try:
        children = list(store.iterdir())
    except OSError:
        return []
    found: list[Entry] = []
    for child in children:
        if child.name.startswith("."):
            continue  # a temporary another process is writing
        try:
            st = child.lstat()
            mtime, size = st.st_mtime, st.st_blocks * 512
            if child.is_dir() and not child.is_symlink():
                for dirpath, _dirs, files in os.walk(child):
                    for name in files:
                        f = os.lstat(os.path.join(dirpath, name))
                        mtime = max(mtime, f.st_mtime)
                        size += f.st_blocks * 512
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
) -> list[Entry]:
    """Remove the victims of STORE (nothing when DRY_RUN); returns them."""
    chosen = victims(scan(store), max_bytes, grace_s, keep, now)
    if not dry_run:
        for e in chosen:
            if e.path.is_dir() and not e.path.is_symlink():
                shutil.rmtree(e.path, ignore_errors=True)
            else:
                with contextlib.suppress(OSError):
                    e.path.unlink()
    return chosen
