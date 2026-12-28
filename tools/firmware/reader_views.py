"""The reader views of a firmware database: the columns, their version and the writer.

A ColdFire and a SHARC database offer the same views, so that a reader (the Workbench) never reads an
inner table. This module is the one place that defines them. Each generator collects a `Content` from its
own tables (tools/coldfire/reader_content.py, tools/sharc_dev/reader_content.py) and `publish` writes it.

    x_function   one function: entry, size in bytes, name and where it comes from, role, description,
                 instruction count, estimated instructions of one call, the paired function
    x_edge       a call or jump between functions; `to_entry` is the function that holds the target, NULL
                 when the target is not known or lies in no function
    x_parameter  a parameter of a page, per track or of the master
    x_reads      which function reads which parameter, and how
    x_evidence   how we know: names, declarations and notes of a function, with where each comes from
    x_string     a string and the function that refers to it
    x_meta       version of these views, release, image hash, build date, and each missing part
    x_search     full-text table over functions, parameters and strings; use SEARCH_SQL

A part that a database does not have is an empty view and a `missing:<view or column>` row in x_meta.
Addresses are the processor's own: byte addresses on ColdFire, short words on SHARC. `size` is bytes.
`cost` is a static estimate of the instructions that one call executes in the function's own code, NULL
when a loop count is not a constant. Values of `x_edge.kind`: call, jump, indirect_call, indirect_jump;
of `name_source`: declared, finding, note, carried, symbol, rule; of `scope`: track, master.

A reader first reads `views_version` from x_meta. A database without x_meta, or with another number, was
built by another version of the code: the reader shows the command that adds the views again
(tools/firmware/add_reader_views.py) and reads nothing else. Any change of a column, of its meaning or of
the values of `kind`, `name_source` or `scope` needs a new VERSION.
"""

from __future__ import annotations

import sqlite3
from collections import defaultdict
from collections.abc import Mapping, Sequence
from dataclasses import dataclass, field
from typing import Any

VERSION = 1

VIEWS: dict[str, tuple[tuple[str, str], ...]] = {
    "x_function": (
        ("entry", "INTEGER"),
        ("size", "INTEGER"),
        ("name", "TEXT"),
        ("name_source", "TEXT"),
        ("name_mark", "TEXT"),
        ("role", "TEXT"),
        ("text", "TEXT"),
        ("insns", "INTEGER"),
        ("cost", "INTEGER"),
        ("pair_release", "TEXT"),
        ("pair_entry", "INTEGER"),
    ),
    "x_edge": (
        ("from_entry", "INTEGER"),
        ("to_entry", "INTEGER"),
        ("kind", "TEXT"),
        ("site", "INTEGER"),
    ),
    "x_parameter": (
        ("id", "TEXT"),
        ("page", "TEXT"),
        ("name", "TEXT"),
        ("short", "TEXT"),
        ("scope", "TEXT"),
        ("alias", "TEXT"),
    ),
    "x_reads": (("entry", "INTEGER"), ("parameter_id", "TEXT"), ("how", "TEXT")),
    "x_evidence": (
        ("entry", "INTEGER"),
        ("kind", "TEXT"),
        ("text", "TEXT"),
        ("ref", "TEXT"),
    ),
    "x_string": (("address", "INTEGER"), ("entry", "INTEGER"), ("text", "TEXT")),
    "x_meta": (("key", "TEXT"), ("value", "TEXT")),
}
INDEXES = {
    "x_function": ("entry",),
    "x_edge": ("from_entry", "to_entry"),
    "x_parameter": ("id",),
    "x_reads": ("entry", "parameter_id"),
    "x_evidence": ("entry",),
    "x_string": ("entry",),
}
SEARCH_COLUMNS = ("kind", "entry", "id", "title", "body")
# The one query of a reader. Bind (match_query(text), limit); no terms means no query.
SEARCH_SQL = (
    "SELECT kind, entry, id, title FROM x_search WHERE x_search MATCH ? "
    "ORDER BY rank, kind, entry, id LIMIT ?"
)
# The trigram index finds a part of a word, from this many characters on.
MIN_TERM = 3


@dataclass
class Content:
    """What one database has to show: rows by view name (dicts by column), and the missing parts."""

    meta: dict[str, str]
    rows: dict[str, list[dict[str, Any]]] = field(
        default_factory=lambda: defaultdict(list)
    )
    missing: dict[str, str] = field(default_factory=dict)


def parameter_id(page: str, name: str, mirror_index: int) -> str:
    """The same text on both processors of a release: the mirror word tells apart equal names."""
    return "%s/%s@%d" % (page, name, mirror_index)


def match_query(text: str) -> str:
    """The FTS5 query for what a person typed: every term must be found. Empty when no term is long enough."""
    terms = [t for t in text.split() if len(t) >= MIN_TERM]
    return " ".join('"%s"' % t.replace('"', '""') for t in terms)


def publish(db: sqlite3.Connection, content: Content) -> None:
    """Replace the views and the search table inside the caller's transaction."""
    db.execute("DROP TABLE IF EXISTS x_search")
    empty = {
        view: "none found in this database"
        for view in VIEWS
        if view != "x_meta" and not content.rows.get(view)
    }
    meta = {
        **content.meta,
        "views_version": str(VERSION),
        **{"missing:" + p: why for p, why in {**empty, **content.missing}.items()},
    }
    for view, columns in VIEWS.items():
        table = "xr_" + view[2:]
        names = [c for c, _t in columns]
        quoted = ", ".join('"%s"' % c for c in names)
        db.execute("DROP VIEW IF EXISTS %s" % view)
        db.execute("DROP TABLE IF EXISTS %s" % table)
        db.execute(
            "CREATE TABLE %s (%s)" % (table, ", ".join('"%s" %s' % c for c in columns))
        )
        rows: Sequence[Mapping[str, Any]] = content.rows.get(view, [])
        if view == "x_meta":
            rows = [{"key": k, "value": v} for k, v in sorted(meta.items())]
        db.executemany(
            "INSERT INTO %s VALUES (%s)" % (table, ",".join("?" * len(names))),
            (tuple(r[c] for c in names) for r in rows),
        )
        for column in INDEXES.get(view, ()):
            db.execute("CREATE INDEX %s_%s ON %s(%s)" % (table, column, table, column))
        db.execute("CREATE VIEW %s AS SELECT %s FROM %s" % (view, quoted, table))
    db.execute(
        "CREATE VIRTUAL TABLE x_search USING fts5(kind UNINDEXED, entry UNINDEXED, "
        "id UNINDEXED, title, body, tokenize='trigram')"
    )
    db.executemany("INSERT INTO x_search VALUES (?,?,?,?,?)", _search_rows(content))


def _address(value: int) -> str:
    return "0x%x FUN_%x" % (value, value)


def _join(*parts: str | None) -> str:
    return "\n".join(dict.fromkeys(p for p in parts if p))


def _search_rows(content: Content) -> list[tuple[Any, ...]]:
    """A function is found by its name, address, role, description, evidence and the parameters it reads."""
    parameters = {p["id"]: p for p in content.rows.get("x_parameter", [])}
    about: dict[int, list[str]] = defaultdict(list)
    for e in content.rows.get("x_evidence", []):
        about[e["entry"]].append(e["text"])
    for r in content.rows.get("x_reads", []):
        p = parameters.get(r["parameter_id"])
        if p:
            about[r["entry"]].append(
                " ".join(filter(None, (p["page"], p["name"], p["short"], p["alias"])))
            )
    out: list[tuple[Any, ...]] = []
    for f in content.rows.get("x_function", []):
        entry = f["entry"]
        out.append(
            (
                "function",
                entry,
                None,
                f["name"] or "FUN_%x" % entry,
                _join(_address(entry), f["role"], f["text"], *about.get(entry, ())),
            )
        )
    for p in parameters.values():
        out.append(
            (
                "parameter",
                None,
                p["id"],
                "%s %s" % (p["page"], p["name"]),
                _join(p["short"], p["alias"], p["scope"]),
            )
        )
    for s in content.rows.get("x_string", []):
        out.append(
            ("string", s["entry"], None, s["text"], "0x%x" % s["address"]),
        )
    return out
