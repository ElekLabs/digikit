"""Add the reader views (tools/firmware/reader_views.py) to built firmware databases, or renew them.

    uv run python -m tools.firmware.add_reader_views out/firmware/dt2-1.17/dsp/firmware.sqlite ...

`fw build` does this itself. The command is for a database that an older version of the code built: it reads
only that database and the files of the repository, and changes nothing else in it.
"""

from __future__ import annotations

import argparse
import sqlite3
import sys
import time
from contextlib import closing
from pathlib import Path

from tools.coldfire import reader_content as coldfire_content
from tools.firmware.query_db import _has
from tools.sharc_dev import reader_content as sharc_content


def add(path: str) -> None:
    """One transaction; a failure leaves the database as it was."""
    if not Path(path).is_file():
        raise SystemExit("add_reader_views: no database %s" % path)
    with closing(sqlite3.connect(path)) as db, db:
        db.execute("BEGIN IMMEDIATE")
        if not (_has(db, "meta") and _has(db, "functions")):
            raise SystemExit("add_reader_views: %s is no firmware database" % path)
        # Only the SHARC database keeps its decoded instructions.
        if _has(db, "insn"):
            _refuse_ai_names(db, path)
            sharc_content.publish(db)
        else:
            coldfire_content.publish(db)


def _refuse_ai_names(db: sqlite3.Connection, path: str) -> None:
    """A catalog from before the AI notes left the names still names functions from them. The views cannot
    repair that: the catalog has to be written again."""
    if not _has(db, "catalog"):
        return
    if db.execute(
        "SELECT 1 FROM catalog WHERE name_source IN ('note', 'carried') LIMIT 1"
    ).fetchone():
        raise SystemExit(
            "add_reader_views: %s names functions from AI notes. Build it again: "
            "uv run python -m tools.coldfire.fw build -i <release> --core dsp "
            "--other <paired release>" % path
        )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("databases", nargs="+")
    args = ap.parse_args(argv)
    for path in args.databases:
        start = time.time()
        add(path)
        print("%s: reader views added, %.1f s" % (path, time.time() - start))
    return 0


if __name__ == "__main__":
    sys.exit(main())
