"""What the reader views of a SHARC database say about names and observations
(tools/sharc_dev/reader_content.py), over one made-up database."""

import sqlite3
from contextlib import closing
from pathlib import Path

import pytest

from tools.firmware import add_reader_views
from tools.firmware import reader_views as rv
from tools.sharc_dev import sharc_ai_notes as an
from tools.sharc_dev import sharc_names as sn
from tools.sharc_dev import sharc_observations as so
from tools.sharc_dev import sharc_working_names as wn
from tools.sharc_dev.sharcdb.schema import open_db

NAMED = sn.Name("biquad step", "finding", "72", "D", "One step.", ("dt2-0", 1))


def observed(case: str, parameter: str, function: int | None, cls: str, ms=0.5):
    return so.Observation("img", case, parameter, function, cls, ms, 1)


def made(
    path: Path, rows: list[so.Observation], names: dict[int, sn.Name]
) -> sqlite3.Connection:
    """Functions 16 and 32, the first loads the resonance word; `names` win, `rows` were observed."""
    with closing(open_db(str(path))) as db, db:
        db.execute("INSERT INTO meta(image, key, value) VALUES ('img', 'x', 'y')")
        for entry in (16, 32):
            db.execute(
                "INSERT INTO functions(image, entry_sw, end_sw, n_insns) "
                "VALUES ('img', ?, ?, 2)",
                (entry, entry + 8),
            )
        db.execute(
            'CREATE TABLE frame_params (image, "offset", page, parameter, short_name, '
            "scope, mirror_index)"
        )
        db.execute('CREATE TABLE param_reads (image, function_sw, "offset", sw)')
        for offset, word in ((2, "Resonance"), (4, "Base")):
            db.execute(
                "INSERT INTO frame_params VALUES ('img', ?, 'Filter', ?, '', 'track', ?)",
                (offset, word, offset),
            )
        db.execute("INSERT INTO param_reads VALUES ('img', 16, 2, 17)")
        db.execute(
            "CREATE TABLE catalog (addr, known_name, name_source, name_mark, role, "
            "name_text, pair_addr, name_ref)"
        )
        for entry, n in names.items():
            db.execute(
                "INSERT INTO catalog VALUES (?, ?, ?, ?, 'voice', ?, NULL, ?)",
                (entry, n.name, n.source, n.mark, n.text, n.ref),
            )
        db.execute("CREATE TABLE function_index_meta (key TEXT, value TEXT)")
        so.write(db, rows)
        wn.write(db, "img", wn.working_names(rows))
        sn.write_origins(db, "img", names)
    add_reader_views.add(str(path))
    return sqlite3.connect(path)


def test_names_have_clean_fields(tmp_path: Path) -> None:
    names = {16: NAMED, 32: sn.Name("filter", "rule", "sharcinv", "O", "")}
    with closing(made(tmp_path / "db.sqlite", [], names)) as db:
        assert db.execute(
            "SELECT name, label, name_source, mark, carried_from_release, "
            "carried_from_entry, text FROM x_function ORDER BY entry"
        ).fetchall() == [
            ("biquad step", None, "finding", "guess", "dt2-0", 1, "One step."),
            (None, "filter", None, None, None, None, None),
        ]


def test_a_decoder_label_is_evidence_of_its_own_kind(tmp_path: Path) -> None:
    path = tmp_path / "db.sqlite"
    names = {16: NAMED, 32: sn.Name("filter", "rule", "sharcinv", "O", "")}
    with closing(made(path, [], names)) as db, db:
        db.execute(
            "CREATE TABLE function_anchors "
            "(function_sw, site_sw, name, mark, description)"
        )
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        assert db.execute(
            "SELECT entry, kind FROM x_evidence ORDER BY entry"
        ).fetchall() == [(16, "name"), (32, "label")]


def test_an_ai_note_is_evidence_of_its_own_kind_and_names_nothing(
    tmp_path: Path,
) -> None:
    path = tmp_path / "db.sqlite"
    with closing(made(path, [], {})) as db, db:
        an.write(db, "img", {16: an.AiNote("mixer", "Adds.", "low", "dt2-0", 1)})
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        assert db.execute(
            "SELECT name, text, mark FROM x_function WHERE entry=16"
        ).fetchone() == (None, None, None)
        assert db.execute(
            "SELECT kind, text, ref FROM x_evidence WHERE entry=16"
        ).fetchall() == [
            (
                "ai_note",
                "mixer: Adds.",
                "written by AI for dt2-0 0x000001, confidence low",
            )
        ]
        # found by its text, in a row of its own
        assert db.execute(
            "SELECT kind, entry FROM x_search WHERE x_search MATCH 'mixer'"
        ).fetchall() == [("ai_note", 16)]


def test_a_catalog_that_names_from_ai_notes_has_to_be_built_again(
    tmp_path: Path,
) -> None:
    path = tmp_path / "db.sqlite"
    names = {16: sn.Name("biquad step", "carried", "", "O", "")}
    with pytest.raises(SystemExit, match="Build it again"):
        made(path, [], names)


def test_responses_are_their_own_view_with_one_answer_on_every_case(
    tmp_path: Path,
) -> None:
    rows = [
        observed("frame+2=1", "Filter:Resonance", 16, "signal", 0.1),
        observed("frame+2=2", "Filter:Resonance", 16, "derive", 0.7),
        observed("frame+4=1", "Filter:Base", 16, "signal", None),
        observed("frame+4=2", "Filter:Base", None, "none", None),
    ]
    with closing(made(tmp_path / "db.sqlite", rows, {})) as db:
        assert db.execute("SELECT parameter_id, how FROM x_reads").fetchall() == [
            ("Filter/Resonance@2", "direct load of its frame word")
        ]
        assert db.execute(
            "SELECT entry, parameter_id, case_id, how, first_ms FROM x_responds "
            "ORDER BY case_id"
        ).fetchall() == [
            (16, "Filter/Resonance@2", "frame+2=1", "derives", 0.7),
            (16, "Filter/Resonance@2", "frame+2=2", "derives", 0.7),
            (16, "Filter/Base@4", "frame+4=1", "signal", None),
        ]
        silent = db.execute(
            "SELECT count(*) FROM x_evidence WHERE kind='observed' AND entry IS NULL"
        )
        assert silent.fetchone() == (1,)


def test_a_name_that_wins_and_an_observation_stay_two_facts(tmp_path: Path) -> None:
    rows = [observed("frame+2=1", "Filter:Resonance", 16, "derive")]
    with closing(made(tmp_path / "db.sqlite", rows, {16: NAMED})) as db:
        assert db.execute(
            "SELECT name, text FROM x_function WHERE entry=16"
        ).fetchone() == ("biquad step", "One step.")
        assert (
            "name",
            "observed name: filter: derives resonance",
            "observed",
        ) in db.execute(
            "SELECT kind, text, ref FROM x_evidence WHERE entry=16"
        ).fetchall()
        assert db.execute(
            "SELECT entry FROM x_search WHERE x_search MATCH 'resonance' "
            "AND kind='function'"
        ).fetchall() == [(16,)]


def test_an_observed_name_that_wins_is_not_said_twice(tmp_path: Path) -> None:
    rows = [observed("frame+2=1", "Filter:Resonance", 16, "derive")]
    with closing(made(tmp_path / "db.sqlite", rows, wn.working_names(rows))) as db:
        assert db.execute(
            "SELECT count(*) FROM x_evidence WHERE text LIKE 'observed name:%'"
        ).fetchone() == (0,)


def test_a_version_1_database_is_lifted(tmp_path: Path) -> None:
    path = tmp_path / "db.sqlite"
    with closing(made(path, [], {})) as db, db:
        # What version 1 left: its number and no x_responds.
        db.execute("DROP VIEW x_responds")
        db.execute("DROP TABLE xr_responds")
        db.execute("UPDATE xr_meta SET value='1' WHERE key='views_version'")
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        meta = dict(db.execute("SELECT key, value FROM x_meta"))
        assert meta["views_version"] == str(rv.VERSION)
        assert db.execute("SELECT * FROM x_responds").fetchall() == []
