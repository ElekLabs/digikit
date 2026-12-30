"""A release's database, which every checkout shares through out/: the analysis tables of this
package and, on top of them, the catalog (tools/sharc_dev/sharc_catalog.py).

It is replaced only by one that is at least as complete. A caller that needs only the analysis never
takes the catalog away: it gets a database of its own checkout.
"""

from __future__ import annotations

import os
import re
import sqlite3
import sys
from collections.abc import Iterator
from contextlib import closing, contextmanager, suppress
from pathlib import Path

from tools.firmware.query_db import ROOT

from .build import build_database, why_stale
from .schema import layers

PRIVATE_DIR = os.path.join(ROOT, "dist", "sharcdb")


class ReleaseDatabase:
    def __init__(self, path: str, private_dir: str | None = None):
        self._path = path
        self._private_dir = private_dir or PRIVATE_DIR

    def analysis(
        self, blob_path, *, name, min_depth=8, blocks=None, force=False
    ) -> dict:
        """A current analysis of `blob_path`: the result of build_database, whose "path" is the shared
        database, or this checkout's own when the shared one is stale and has a catalog."""
        path, reason = self._path, ""
        if layers(path):
            reason = (
                "a forced build"
                if force
                else why_stale(blob_path, path, name, min_depth, blocks)
            )
        if reason:
            path = os.path.join(self._private_dir, name + ".sqlite")
        result = build_database(
            blob_path,
            path,
            name=name,
            min_depth=min_depth,
            blocks=blocks,
            force=force,
        )
        if reason:
            print(
                "sharcdb: using %s, not the shared %s (%s, and it has a catalog). Renew: "
                "uv run python -m tools.coldfire.fw build -i %s --core dsp --other %s"
                % (path, self._path, reason, name, self._peer()),
                file=sys.stderr,
            )
        return result

    def _peer(self) -> str:
        """The release that the database records as its pair."""
        source = Path(self._path).resolve().as_uri() + "?mode=ro"
        with closing(sqlite3.connect(source, uri=True)) as db:
            try:
                row = db.execute(
                    "SELECT value FROM function_index_meta WHERE key='pair_image'"
                ).fetchone()
            except sqlite3.OperationalError:
                row = None
        return row[0] if row and row[0] else "PEER"

    def _remove_leftovers(self) -> None:
        """Remove the staged files of interrupted builds, whose process is gone."""
        folder, base = os.path.split(os.path.abspath(self._path))
        staged = re.compile(
            r"\.?%s\.next-(\d+)(\.tmp-\d+-\d+)?(-journal)?" % re.escape(base)
        )
        for entry in os.listdir(folder) if os.path.isdir(folder) else ():
            match = staged.fullmatch(entry)
            if match and not _running(int(match[1])):
                with suppress(FileNotFoundError):
                    os.remove(os.path.join(folder, entry))

    @contextmanager
    def replacement(self, blob_path: str, *, name: str) -> Iterator[str]:
        """A file next to the database with a current analysis (and what the database has on top of
        it, when that analysis is current). The caller completes it; it replaces the database only
        when the block ends without an error. Without `blob_path` the database is copied."""
        self._remove_leftovers()
        staged = "%s.next-%d" % (self._path, os.getpid())
        try:
            if os.path.isfile(blob_path) and why_stale(blob_path, self._path, name):
                build_database(blob_path, staged, name=name)
            else:
                source = Path(self._path).resolve().as_uri() + "?mode=ro"
                with (
                    closing(sqlite3.connect(source, uri=True)) as old,
                    closing(sqlite3.connect(staged)) as new,
                ):
                    old.backup(new)
            yield staged
            os.replace(staged, self._path)
        finally:
            if os.path.exists(staged):
                os.remove(staged)


def _running(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True
