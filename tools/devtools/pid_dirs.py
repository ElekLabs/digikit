"""pid_dirs: directories named after the process that made them, removed once that process is gone.

`out/runs/.cache/images/<pid>/` holds one harness process's private patched images; nothing removes it.
"""

from __future__ import annotations

import os
import shutil
import time
from pathlib import Path

from tools.devtools.newest_mtime import newest_mtime

MIN_AGE_S = 86400  # a dead process's directory is kept this long after its last change


def pid_running(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True  # it exists, owned by someone else
    return True


def dead_dirs(
    root: Path,
    min_age_s: float = MIN_AGE_S,
    own_pid: int | None = None,
    now: float | None = None,
    running=pid_running,
) -> list[Path]:
    """The numeric-named directories of ROOT whose process is gone and in which nothing changed (newest mtime inside) for MIN_AGE_S."""
    own_pid = os.getpid() if own_pid is None else own_pid
    now = time.time() if now is None else now
    try:
        children = list(root.iterdir())
    except OSError:
        return []
    found = []
    for d in sorted(children):
        try:
            if not d.name.isdigit() or d.is_symlink() or not d.is_dir():
                continue
            pid = int(d.name)
            if pid == own_pid or running(pid) or now - newest_mtime(d) < min_age_s:
                continue
        except OSError:
            continue
        found.append(d)
    return found


def sweep(root: Path, min_age_s: float = MIN_AGE_S) -> list[Path]:
    """Remove `dead_dirs(root)`; returns them."""
    found = dead_dirs(root, min_age_s)
    for d in found:
        shutil.rmtree(d, ignore_errors=True)
    return found
