"""Content-named card folders and images, shared by every lane (`out/` is one folder for all of them).

A folder that a cell mounts is named after what is in it. It is built beside its place, moved there in one step and never
changed afterwards, so equal content is one folder and different content never shares one. A use refreshes the mtime of
the entry: `tools.devtools.clean_runs` removes entries by the age of their last use.
"""

from __future__ import annotations

import hashlib
import os
import shutil
import tempfile
from collections.abc import Callable, Mapping
from pathlib import Path


def publish(final: Path, build: Callable[[Path], None]) -> Path:
    """FINAL, made by BUILD if it does not exist: BUILD writes the file or folder at the path it gets, in a private
    directory beside FINAL, and one rename puts it in place. A build that fails leaves nothing at FINAL."""
    if final.exists():
        os.utime(final)
        return final
    final.parent.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix=f".{final.name}.", dir=final.parent))
    try:
        built = work / final.name
        build(built)
        try:
            os.rename(built, final)
        except OSError:
            if not final.exists():  # not another builder that was first
                raise
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return final


class CardFolders:
    """The card folders below ROOT."""

    def __init__(self, root: Path) -> None:
        self._root = root

    def of(self, files: Mapping[str, bytes]) -> Path:
        """The folder that holds exactly FILES (`/` paths relative to it)."""
        digest = hashlib.sha256()
        for name, data in sorted(files.items()):
            digest.update(name.encode() + b"\0" + hashlib.sha256(data).digest())

        def build(folder: Path) -> None:
            folder.mkdir()
            for name, data in files.items():
                to = folder / name
                to.parent.mkdir(parents=True, exist_ok=True)
                to.write_bytes(data)

        return publish(self._root / digest.hexdigest()[:16], build)
