"""A release's database, which every checkout shares through out/: the analysis tables of this
package and, on top of them, the catalog (tools/sharc_dev/sharc_catalog.py).

It is replaced only by one that is at least as complete. A caller that needs only the analysis never
takes the catalog away: it gets a database of its own checkout.
"""

from __future__ import annotations

import os
import sqlite3
import sys
from collections.abc import Iterator
from contextlib import closing, contextmanager
from pathlib import Path

from tools.firmware.query_db import ROOT

from .build import build_database, is_current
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
        path = self._path
        if layers(path) and (
            force or not is_current(blob_path, path, name, min_depth, blocks)
        ):
            path = os.path.join(self._private_dir, name + ".sqlite")
        result = build_database(
            blob_path,
            path,
            name=name,
            min_depth=min_depth,
            blocks=blocks,
            force=force,
        )
        if path != self._path and not result["skipped"]:
            print(
                "sharcdb: %s has a catalog and is from other analysis sources: kept, built %s. "
                "Renew the shared one with `fw build` (docs/FIRMWARE.md)."
                % (self._path, path),
                file=sys.stderr,
            )
        return result

    @contextmanager
    def replacement(self, blob_path: str, *, name: str) -> Iterator[str]:
        """A file next to the database with a current analysis (and what the database has on top of
        it, when that analysis is current). The caller completes it; it replaces the database only
        when the block ends without an error. Without `blob_path` the database is copied."""
        staged = "%s.next-%d" % (self._path, os.getpid())
        try:
            if os.path.isfile(blob_path) and not is_current(
                blob_path, self._path, name
            ):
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
