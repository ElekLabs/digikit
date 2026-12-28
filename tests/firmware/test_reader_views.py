"""The contract of the reader views (tools/firmware/reader_views.py), over one made-up database of each
kind: both offer the same columns, keep unknown targets as NULL, say what is missing and answer one search."""

import sqlite3
from collections.abc import Iterator
from contextlib import closing
from pathlib import Path

import pytest

from tools.coldfire import cfdb
from tools.firmware import add_reader_views
from tools.firmware import reader_views as rv
from tools.sharc_dev.sharcdb.schema import open_db as open_sharc_db

CF = 0x40000100  # a ColdFire function; the next is 0x40000200
SW = 0x1C0100  # a SHARC function; the next is 0x1c0200
IMAGE = "xx-0.00"


def insert(db: sqlite3.Connection, table: str, **row: object) -> None:
    names = ", ".join('"%s"' % n for n in row)
    db.execute(
        "INSERT INTO %s(%s) VALUES (%s)" % (table, names, ",".join("?" * len(row))),
        tuple(row.values()),
    )


def coldfire(path: Path) -> None:
    image = IMAGE + "-emac"
    with closing(cfdb.open_db(path)) as db, db:
        insert(db, "meta", image=image, key="image_sha256", value="abc")
        for entry, name in ((CF, "Knob::turn"), (CF + 0x100, "FUN_40000200")):
            insert(
                db, "functions", image=image, entry=entry, end=entry + 16, name=name,
                size=16,
            )  # fmt: skip
        for target in (CF + 0x100, None):
            insert(
                db, "edges", image=image, site=CF + 2, from_func=CF, to_func=target,
                raw_kind="COMPUTED_CALL",
            )  # fmt: skip
        insert(db, "strings", image=image, addr=0x40001000, text="Cutoff sweep")
        db.execute(
            "CREATE TABLE params (code INTEGER, long_name TEXT, short_name TEXT, "
            "owner_name TEXT, mirror_index INTEGER)"
        )
        insert(
            db, "params", code=1, long_name="Frequency", short_name="FREQ",
            owner_name="Filter", mirror_index=36,
        )  # fmt: skip


def sharc(path: Path) -> None:
    with closing(open_sharc_db(str(path))) as db, db:
        insert(db, "meta", image=IMAGE, key="image_sha256", value="abc")
        for entry in (SW, SW + 0x100):
            insert(
                db, "functions", image=IMAGE, entry_sw=entry, end_sw=entry + 8,
                n_insns=2,
            )  # fmt: skip
        for target in (SW + 0x100, None):
            insert(
                db, "edges", image=IMAGE, from_sw=SW + 2, to_sw=target, kind="call",
                from_function=SW, to_function=target,
            )  # fmt: skip
        insert(db, "strings", image=IMAGE, byte_addr=0x28250000, text="Cutoff sweep")
        db.execute(
            "CREATE TABLE catalog (addr, known_name, name_source, name_mark, role, "
            "name_text, pair_addr, name_ref)"
        )
        insert(
            db, "catalog", addr=SW, known_name="turn", name_source="port",
            name_mark="D", role="voice", name_text="Turns it.", pair_addr=SW,
        )  # fmt: skip
        db.execute("CREATE TABLE function_index_meta (key TEXT, value TEXT)")
        insert(db, "function_index_meta", key="pair_image", value="yy-0.00")
        db.execute(
            'CREATE TABLE frame_params (image, "offset", page, parameter, short_name, '
            "scope, mirror_index)"
        )
        insert(
            db, "frame_params", image=IMAGE, offset=4, page="Filter",
            parameter="Frequency", short_name="FREQ", scope="track", mirror_index=36,
        )  # fmt: skip
        db.execute('CREATE TABLE param_reads (image, function_sw, "offset", sw)')
        insert(db, "param_reads", image=IMAGE, function_sw=SW, offset=4, sw=SW)


KINDS = {"coldfire": (coldfire, CF), "sharc": (sharc, SW)}


@pytest.fixture(params=sorted(KINDS))
def made(
    request: pytest.FixtureRequest, tmp_path: Path
) -> Iterator[tuple[sqlite3.Connection, int, str]]:
    build, entry = KINDS[request.param]
    path = tmp_path / "firmware.sqlite"
    build(path)
    add_reader_views.add(str(path))
    add_reader_views.add(str(path))  # safe to repeat
    with closing(sqlite3.connect(path)) as db:
        yield db, entry, request.param


def meta(db: sqlite3.Connection) -> dict[str, str]:
    return dict(db.execute("SELECT key, value FROM x_meta"))


def search(db: sqlite3.Connection, text: str) -> list[tuple]:
    return db.execute(rv.SEARCH_SQL, (rv.match_query(text), 20)).fetchall()


def test_every_view_has_the_columns_of_the_contract(made) -> None:
    db = made[0]
    for view, columns in rv.VIEWS.items():
        found = db.execute("PRAGMA table_info(%s)" % view).fetchall()
        assert [(c[1], c[2]) for c in found] == list(columns), view
    found = db.execute("PRAGMA table_info(x_search)").fetchall()
    assert [c[1] for c in found] == list(rv.SEARCH_COLUMNS)


def test_a_reader_sees_the_version_and_the_missing_parts(made) -> None:
    db, _entry, kind = made
    facts = meta(db)
    assert facts["views_version"] == str(rv.VERSION)
    assert (facts["cpu"], facts["release"], facts["image_sha256"]) == (
        kind,
        IMAGE,
        "abc",
    )
    # An empty view is never silent.
    for view in rv.VIEWS:
        if not db.execute("SELECT 1 FROM %s" % view).fetchone():
            assert "missing:" + view in facts, view


def test_an_unknown_target_is_a_row_with_null(made) -> None:
    db, entry, _kind = made
    targets = db.execute(
        "SELECT to_entry FROM x_edge WHERE from_entry=? ORDER BY to_entry", (entry,)
    ).fetchall()
    assert targets == [(None,), (entry + 0x100,)]


def test_one_search_finds_a_function_a_parameter_and_a_string(made) -> None:
    db, entry, _kind = made
    by_alias = {row[0] for row in search(db, "cutoff")}
    assert by_alias >= {"parameter", "string"}
    assert ("function", entry) in {row[:2] for row in search(db, "0x%x" % entry)}
    assert ("function", entry) in {row[:2] for row in search(db, "%x" % entry)}
    assert search(db, 'say "cutoff') == []  # quotes in the input are text


def test_a_sharc_function_shows_its_name_its_reads_and_why(tmp_path: Path) -> None:
    path = tmp_path / "firmware.sqlite"
    sharc(path)
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        row = db.execute(
            "SELECT name, name_source, role, cost, pair_release, pair_entry "
            "FROM x_function WHERE entry=?",
            (SW,),
        ).fetchone()
        assert row[:3] == ("turn", "declared", "voice")
        assert row[4:] == ("yy-0.00", SW)
        assert db.execute("SELECT entry, parameter_id FROM x_reads").fetchall() == [
            (SW, "Filter/Frequency@36")
        ]
        assert ("function", SW) in {r[:2] for r in search(db, "cutoff")}
