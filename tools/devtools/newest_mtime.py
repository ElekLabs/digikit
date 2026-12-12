"""newest_mtime: the age of a tree, for every "is it old enough to delete" decision of the out/ cleanup."""

from __future__ import annotations

import os
from pathlib import Path


def newest_mtime(path: Path) -> float:
    """The newest mtime of PATH and of every file and directory below it (lstat, symlinks are not followed).
    Unreadable entries are skipped; a missing PATH raises OSError."""
    newest = os.lstat(path).st_mtime
    for dirpath, dirs, files in os.walk(path):
        for name in dirs + files:
            try:
                newest = max(newest, os.lstat(os.path.join(dirpath, name)).st_mtime)
            except OSError:
                continue
    return newest
