"""newest_mtime: the age of a tree, for every "is it old enough to delete" decision of the out/ cleanup."""

from __future__ import annotations

import os
import stat
from pathlib import Path


def newest_mtime(path: Path) -> float:
    """The newest mtime of PATH and of every file and directory below it (lstat, symlinks are not followed).
    A file or symlink entry returns its own mtime. Raises OSError when any part of the tree cannot be read or vanishes during the walk, so callers keep
    the entry: age is the cleanup's guarantee, and an unsure age must not make an entry look old."""
    st = os.lstat(path)
    newest = st.st_mtime
    if not stat.S_ISDIR(st.st_mode):
        return newest

    def fail(err: OSError) -> None:
        raise err

    for dirpath, dirs, files in os.walk(path, onerror=fail):
        for name in dirs + files:
            newest = max(newest, os.lstat(os.path.join(dirpath, name)).st_mtime)
    return newest
