"""The reader views of a firmware database: the columns, their version and the writer.

A ColdFire and a SHARC database offer the same views, so that a reader (the Workbench) never reads an
inner table. This module is the one place that defines them. Each generator collects a `Content` from its
own tables (tools/coldfire/reader_content.py, tools/sharc_dev/reader_content.py) and `publish` writes it.

    x_function   one function: entry, size in bytes, `name` (bare, no `~`) with its `name_source`, `mark`
                 (sure or guess) and, for a name taken from another image, `carried_from_release` and
                 `carried_from_entry`; `label`, the decoder's guess, only where there is no name; role,
                 description, instruction count, estimated instructions of one call, the paired function.
                 A reader that marks a guess (`~`) does so itself, from `mark`, and for every `label`
    x_edge       a call or jump between functions. `to_addr` is the exact target, NULL when it is not
                 known. `to_entry` is the entry of the function that holds the target, also when the target is
                 in its middle; NULL when the target is not known or lies in no function
    x_parameter  a parameter of a page, per track or of the master
    x_reads      which function reads which parameter, and how: loads that the code shows
    x_responds   which function's stores differ when a parameter changes, one row per function, parameter and
                 case that showed it. `how` is derives (in some case it wrote only values that then hold still) or
                 signal; `first_ms` is the earliest of the cases that showed `how`, NULL when not measured. Both
                 are the combined answer, the same on every row of a function and parameter: a reader combines
                 nothing. It is no load: draw no data path from it
    x_evidence   how we know: names, declarations and notes of a function, with where each comes from
    x_string     a string and the function that refers to it
    x_meta       version of these views, release, image hash, build date, each missing part, and `stale`
    x_search     full-text (trigram) table over functions, parameters, strings and AI notes (kind `ai_note`: the
                 note is the body, the title is empty). A reader owns the query and the ranking; a term under three
                 characters needs LIKE, as MATCH cannot find it

A part that a database does not have is an empty view and a `missing:<view or column>` row in x_meta.
Addresses are the processor's own: byte addresses on ColdFire, short words on SHARC. `size` is bytes.
`cost` is a static estimate of the instructions that one call executes in the function's own code, NULL
when a loop count is not a constant. Values of `x_edge.kind`: call, jump, indirect_call, indirect_jump;
of `name_source`: declared, finding, observed, carried, symbol; of `scope`: track, master.
Values of
`x_evidence.kind`: name, label (the decoder's guess, no name), declared, observed, ai_note (written by AI and
not checked: it names nothing); an `observed` row has `entry` NULL when no function differed.
`mark` is decided by `mark_of`.

Version 2 adds x_responds, the name source `observed` and the evidence kind `observed`. In x_function, `mark`
replaces `name_mark`, `label` takes the decoder's guesses out of `name` (the name source `rule` is gone) and
`carried_from_*` is new. A fact to come, such as "checked by a person", is a new column.
Version 3 takes the AI notes out of the names: the name source `note` is gone, the evidence kind `note` is
`ai_note`, x_search has rows of that kind, and `mark` is `sure` only for a symbol of the image and for a declared
or checked name that is marked V.

`uv run python -m tools.firmware.reader_views` prints the schema of the views as SQL, for a reader's test data;
with `--check FILE` it fails when a committed copy differs (a check of python-checks).

A reader first reads `views_version` from x_meta. A database without x_meta, or with another number, was
built by another version of the code: the reader shows the command that adds the views again
(tools/firmware/add_reader_views.py) and reads nothing else. It does the same when x_meta has a `stale`
row: a table that the views were made from (SOURCES) changed after that. Triggers on those tables and a
view that counts them find this, so a step that writes them need not know about the views. A change of the
files of the repository (ports/, names) is not seen: `fw build` or the command renews the views. Any change of a column, of its meaning or of
the values of `kind`, `how`, `mark`, `name_source` or `scope` needs a new VERSION.
"""

from __future__ import annotations

import sqlite3
import sys
from collections import defaultdict
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

VERSION = 3

VIEWS: dict[str, tuple[tuple[str, str], ...]] = {
    "x_function": (
        ("entry", "INTEGER"),
        ("size", "INTEGER"),
        ("name", "TEXT"),
        ("label", "TEXT"),
        ("name_source", "TEXT"),
        ("mark", "TEXT"),
        ("carried_from_release", "TEXT"),
        ("carried_from_entry", "INTEGER"),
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
        ("to_addr", "INTEGER"),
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
    "x_responds": (
        ("entry", "INTEGER"),
        ("parameter_id", "TEXT"),
        ("case_id", "TEXT"),
        ("how", "TEXT"),
        ("first_ms", "REAL"),
    ),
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
    "x_responds": ("entry", "parameter_id"),
    "x_evidence": ("entry",),
    "x_string": ("entry",),
}
SEARCH_COLUMNS = ("kind", "entry", "id", "title", "body")
# The inner tables that the fillers read, of both kinds of database. `publish` refuses to read another one.
SOURCES = (
    "ai_notes",
    "bblocks",
    "catalog",
    "classes",
    "dataref",
    "datarefs",
    "edges",
    "frame_params",
    "func_hash",
    "function_anchors",
    "function_index_meta",
    "function_names",
    "functions",
    "indirect_jumps",
    "insn",
    "loops",
    "matches",
    "mem_access",
    "meta",
    "name_origins",
    "observed",
    "observed_names",
    "param_reads",
    "params",
    "ported",
    "strings",
    "succ",
)
_WATCH = "name LIKE 'xr!_watch!_%' ESCAPE '!'"
_STALE = "a source table changed after these views were written"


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


def mark_of(name_source: str, entry_mark: str = "") -> str:
    """`mark` of a name, on both processors. A symbol is in the image, so it is sure; a declared or written down
    name is sure when its entry is marked V (verified against the image bytes), with or without brackets. Every
    other name is a guess."""
    if name_source == "symbol":
        return "sure"
    if name_source in ("declared", "finding") and entry_mark.strip("[]") == "V":
        return "sure"
    return "guess"


def publish(
    db: sqlite3.Connection, collect: Callable[[sqlite3.Connection], Content]
) -> None:
    """Replace the views and the search table with what `collect` reads, inside the caller's transaction."""
    for (name,) in db.execute(
        "SELECT name FROM sqlite_master WHERE type='trigger' AND " + _WATCH
    ).fetchall():
        db.execute("DROP TRIGGER %s" % name)
    content = _collected(db, collect)
    _write(db, content)
    _watch(db)


def _collected(
    db: sqlite3.Connection, collect: Callable[[sqlite3.Connection], Content]
) -> Content:
    """Run `collect` and refuse a table that is not watched, so that a new source cannot be forgotten."""
    read: set[str] = set()

    def note(action: int, table: str | None, *_: object) -> int:
        if action == sqlite3.SQLITE_READ and table:
            read.add(table)
        return sqlite3.SQLITE_OK

    db.set_authorizer(note)
    try:
        content = collect(db)
    finally:
        db.set_authorizer(None)
    unlisted = read - set(SOURCES) - {"sqlite_master", "sqlite_schema"}
    if unlisted:
        raise RuntimeError(
            "reader views: add to SOURCES: %s" % ", ".join(sorted(unlisted))
        )
    return content


def _watch(db: sqlite3.Connection) -> None:
    """A write to a source table marks the views stale. A dropped table loses its triggers, and a new one
    has none: x_meta sees both by their number."""
    db.execute("DROP TABLE IF EXISTS xr_state")
    db.execute("CREATE TABLE xr_state (stale INTEGER, watched INTEGER)")
    listed = ",".join("'%s'" % t for t in SOURCES)
    tables = db.execute(
        "SELECT name FROM sqlite_master WHERE type='table' AND name IN (%s)" % listed
    ).fetchall()
    db.execute("INSERT INTO xr_state VALUES (0, ?)", (len(tables),))
    for (table,) in tables:
        for action in ("insert", "update", "delete"):
            db.execute(
                "CREATE TRIGGER xr_watch_%s_%s AFTER %s ON %s "
                "BEGIN UPDATE xr_state SET stale=1; END"
                % (table, action, action, table)
            )
    db.execute("DROP VIEW x_meta")
    db.execute(
        "CREATE VIEW x_meta AS SELECT key, value FROM xr_meta UNION ALL "
        "SELECT 'stale', '%s' WHERE (SELECT stale FROM xr_state) OR "
        "(SELECT count(*) FROM sqlite_master WHERE type='trigger' AND %s) <> "
        "3 * (SELECT watched FROM xr_state) OR (SELECT count(*) FROM sqlite_master "
        "WHERE type='table' AND name IN (%s)) <> (SELECT watched FROM xr_state)"
        % (_STALE, _WATCH, listed)
    )


def _write(db: sqlite3.Connection, content: Content) -> None:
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
    for view in VIEWS:
        db.execute("DROP VIEW IF EXISTS %s" % view)
        db.execute("DROP TABLE IF EXISTS %s" % _table(view))
    for statement in schema():
        db.execute(statement)
    for view, columns in VIEWS.items():
        names = [c for c, _t in columns]
        rows: Sequence[Mapping[str, Any]] = content.rows.get(view, [])
        if view == "x_meta":
            rows = [{"key": k, "value": v} for k, v in sorted(meta.items())]
        db.executemany(
            "INSERT INTO %s VALUES (%s)" % (_table(view), ",".join("?" * len(names))),
            (tuple(r[c] for c in names) for r in rows),
        )
    db.executemany("INSERT INTO x_search VALUES (?,?,?,?,?)", _search_rows(content))


def _table(view: str) -> str:
    return "xr_" + view[2:]


def schema() -> list[str]:
    """The statements that make the empty views and the search table: what the writer runs."""
    out = []
    for view, columns in VIEWS.items():
        table = _table(view)
        quoted = ", ".join('"%s"' % c for c, _t in columns)
        out.append(
            "CREATE TABLE %s (%s)" % (table, ", ".join('"%s" %s' % c for c in columns))
        )
        out.extend(
            "CREATE INDEX %s_%s ON %s(%s)" % (table, column, table, column)
            for column in INDEXES.get(view, ())
        )
        out.append("CREATE VIEW %s AS SELECT %s FROM %s" % (view, quoted, table))
    out.append(
        "CREATE VIRTUAL TABLE x_search USING fts5(%s, tokenize='trigram')"
        % ", ".join(
            c + (" UNINDEXED" if c in ("kind", "entry", "id") else "")
            for c in SEARCH_COLUMNS
        )
    )
    return out


def schema_sql() -> str:
    """`schema` as a script, with the version row, for a reader's test data."""
    lines = [
        "-- Generated: uv run python -m tools.firmware.reader_views",
        *(statement + ";" for statement in schema()),
        "INSERT INTO xr_meta VALUES ('views_version', '%d');" % VERSION,
    ]
    return "\n".join(lines) + "\n"


def _address(value: int) -> str:
    return "0x%x FUN_%x" % (value, value)


def _join(*parts: str | None) -> str:
    return "\n".join(dict.fromkeys(p for p in parts if p))


def _search_rows(content: Content) -> list[tuple[Any, ...]]:
    """A function is found by its name, address, role, description, evidence and the parameters it reads or
    responds to."""
    parameters = {p["id"]: p for p in content.rows.get("x_parameter", [])}
    about: dict[int, list[str]] = defaultdict(list)
    notes: list[dict[str, Any]] = []
    for e in content.rows.get("x_evidence", []):
        if e["kind"] == "ai_note":  # a row of its own, so that a reader can rank it
            notes.append(e)
        else:
            about[e["entry"]].append(e["text"])
    for r in [*content.rows.get("x_reads", []), *content.rows.get("x_responds", [])]:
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
                f["name"] or f["label"] or "FUN_%x" % entry,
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
    out.extend(("ai_note", n["entry"], None, "", n["text"]) for n in notes)
    return out


def main(argv: list[str]) -> int:
    """Print the schema, or with `--check FILE` fail when the committed copy is not what the code writes."""
    if argv[:1] != ["--check"]:
        print(schema_sql(), end="")
        return 0
    if Path(argv[1]).read_text() == schema_sql():
        return 0
    print(
        "%s is stale: uv run python -m tools.firmware.reader_views > %s"
        % (argv[1], argv[1])
    )
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
