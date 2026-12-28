"""Observed files and the naming rules of tools/sharc_dev/sharc_observed.py, on made-up data."""

import sqlite3
from contextlib import closing
from pathlib import Path

import pytest

from tools.firmware import add_reader_views, catalog_page
from tools.firmware.query_db import FwError
from tools.sharc_dev import sharc_names as sn
from tools.sharc_dev import sharc_observed as so
from tools.sharc_dev.sharcdb.schema import open_db

HEADER = "\t".join(so.COLUMNS) + "\n"
RESONANCE = "Filter:Feedback,Filter:Gain,Filter:Resonance"


def row(case: str, parameter: str, function: int | None, cls: str) -> so.Row:
    ms = None if function is None else 0.5
    return so.Row("img", case, parameter, function, cls, ms, 1 if function else 0)


def line(image: str, function: str) -> str:
    return f"{image}\tframe+2=0x0001\tFilter:Base\t{function}\tderive\t0.5\t1\n"


def test_rows_of_another_image_or_of_no_function_are_reported_and_left_out(
    tmp_path: Path,
) -> None:
    (tmp_path / "a.tsv").write_text(
        HEADER + line("img", "0x10") + line("old", "0x10") + line("img", "0x99")
    )
    (tmp_path / "b.tsv").write_text(HEADER + line("img", "0x10"))
    said: list[str] = []
    rows = so.read(tmp_path, {"img", "syx"}, "img", {0x10}, None, said.append)
    assert [(r.image, r.function) for r in rows] == [("img", 0x10)]
    assert [s.split(": ")[1] for s in said] == [
        "ignored 1 rows of another image",
        "ignored 1 rows that name no function",
    ]


@pytest.mark.parametrize("text", ["other\theader\n", HEADER + "too\tshort\n"])
def test_a_malformed_file_is_an_error(tmp_path: Path, text: str) -> None:
    (tmp_path / "a.tsv").write_text(text)
    with pytest.raises(FwError):
        so.read(tmp_path, {"img"}, "img", {0x10}, None)


def test_one_page_is_named_after_it_and_counts_what_does_not_fit() -> None:
    words = [
        "Filter:Frequency",
        RESONANCE,
        "Filter:Filter Type,Filter:Lowpass Filter,Filter:Q",
        "Filter:Env. Depth",
        "Filter:Key Tracking",
    ]
    assert so.working_name(words) == "filter: derives frequency, resonance, type +2"
    assert len("~" + so.working_name(words)) < 48


def test_pages_of_one_kind_and_of_many() -> None:
    assert so.working_name(["Chorus:Depth", "Reverb:Pre-delay"]) == (
        "fx: derives depth, pre-delay"
    )
    source = "Sample:Tune,Slice:Tune"
    assert so.working_name([source]) == "source: derives tune"
    two = ["Amp:Volume", "Filter:Base"]
    assert so.working_name(two) == "derives from several pages (2)"
    four = two + ["Master:Ratio", "Delay:Pingpong"]
    assert so.working_name(four) == "derives many parameters (4)"


def test_only_derived_state_names_a_function() -> None:
    rows = [
        row("frame+2=1", "Filter:Base", 0x10, "derive"),
        row("frame+4=1", "Amp:Volume", 0x10, "signal"),
        row("frame+2=1", "Filter:Base", 0x20, "signal"),
        row("frame+2=1", "Filter:Base", 0x30, "take"),
    ]
    names = so.working_names(rows)
    assert list(names) == [0x10]
    assert names[0x10].name == "filter: derives base"
    assert sn.symbol_name(0x10, names[0x10]) == "~filter: derives base"


def test_a_hand_read_name_ranks_above_an_observation_unless_it_is_doubtful() -> None:
    def name(source: str, confidence: str = "") -> sn.Name:
        return sn.Name(source + confidence, source, "", "D", "does it.", confidence)

    best_first = [
        name("port"),
        name("finding"),
        name("note"),
        name("carried", "medium"),
        name("observed"),
        name("carried", sn.OBSERVED),
        name("carried", "low"),
        name("rule"),
    ]
    for better, worse in zip(best_first, best_first[1:], strict=False):
        assert sn.choose([{1: worse}, {1: better}])[1].name == better.name


def test_a_name_is_carried_over_a_strict_pair_only() -> None:
    peer = {0x100: sn.Name("filter: derives base", "observed", "", "D", "")}
    carried = sn.carried_pairs(
        {0x10: (0x100, "strict"), 0x20: (0x100, "shape")}, peer, "dt2-0"
    )
    assert carried == {
        0x10: sn.Name(
            "filter: derives base",
            "carried",
            "dt2-0 0x000100, observed",
            "D",
            "",
            sn.OBSERVED,
        )
    }


def test_a_case_without_effect_is_a_fact_that_proves_nothing() -> None:
    rows = [row("frame+6=1", "Delay:Delay Time", None, "none")]
    assert so.no_effects(rows) == [
        (
            "Delay Time: no effect in this case; not proof that nothing responds to it",
            "observed, case frame+6=1",
        )
    ]
    assert so.responses(rows) == [] and so.working_names(rows) == {}


def made(path: Path, rows: list[so.Row], *catalog: tuple) -> None:
    """A DSP database with one function (entry 16) that loads the resonance word, and `rows` observed."""
    with closing(open_db(str(path))) as db, db:
        db.execute("INSERT INTO meta(image, key, value) VALUES ('img', 'x', 'y')")
        db.execute(
            "INSERT INTO functions(image, entry_sw, end_sw, n_insns) "
            "VALUES ('img', 16, 24, 2)"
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
        for name in catalog:
            db.execute(
                "CREATE TABLE catalog (addr, known_name, name_source, name_mark, role, "
                "name_text, pair_addr, name_ref)"
            )
            db.execute(
                "INSERT INTO catalog VALUES (16, ?, ?, ?, 'voice', ?, NULL, ?)", name
            )
            db.execute("CREATE TABLE function_index_meta (key TEXT, value TEXT)")
        so.write(db, rows)


def test_responses_are_their_own_view_and_reads_hold_loads_only(
    tmp_path: Path,
) -> None:
    path = tmp_path / "firmware.sqlite"
    made(
        path,
        [
            row("frame+2=1", "Filter:Resonance", 16, "signal"),
            row("frame+2=2", "Filter:Resonance", 16, "derive"),
            row("frame+4=1", "Filter:Base", 16, "signal")._replace(first_ms=None),
            row("frame+4=2", "Filter:Base", None, "none"),
        ],
    )
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        assert db.execute("SELECT parameter_id, how FROM x_reads").fetchall() == [
            ("Filter/Resonance@2", "direct load of its frame word")
        ]
        assert db.execute(
            "SELECT entry, parameter_id, how, first_ms, case_id FROM x_responds "
            "ORDER BY case_id"
        ).fetchall() == [
            (16, "Filter/Resonance@2", "signal", 0.5, "frame+2=1"),
            (16, "Filter/Resonance@2", "derives", 0.5, "frame+2=2"),
            (16, "Filter/Base@4", "signal", None, "frame+4=1"),
        ]
        evidence = db.execute(
            "SELECT entry, text FROM x_evidence WHERE kind='observed'"
        ).fetchall()
        assert (16, "responds to Filter Base: changes the signal") in evidence
        assert (
            16,
            "responds to Filter Resonance: derives state, first after 0.500 ms",
        ) in evidence
        assert [entry for entry, _t in evidence].count(None) == 1


def test_a_carried_name_that_wins_still_shows_what_was_observed(
    tmp_path: Path,
) -> None:
    rows = [row("frame+2=1", "Filter:Resonance", 16, "derive")]
    note = sn.Name("biquad step", "carried", "dt2-0 0x10", "O", "One step.", "high")
    named = sn.choose([so.working_names(rows), {16: note}])[16]
    assert named.name == "biquad step"
    assert named.text == "One step. Observed: filter: derives resonance."
    path = tmp_path / "firmware.sqlite"
    made(path, rows, (named.name, named.source, named.mark, named.text, named.ref))
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        assert db.execute("SELECT name FROM x_function").fetchone() == ("biquad step",)
        kinds = db.execute("SELECT kind FROM x_evidence WHERE entry=16").fetchall()
        assert ("observed",) in kinds
        found = db.execute(
            "SELECT entry FROM x_search WHERE x_search MATCH 'resonance' "
            "AND kind='function'"
        ).fetchall()
        assert found == [(16,)]


def test_a_version_1_database_is_lifted(tmp_path: Path) -> None:
    path = tmp_path / "firmware.sqlite"
    made(path, [])
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db, db:
        # What version 1 left: its number and no x_responds.
        db.execute("DROP VIEW x_responds")
        db.execute("DROP TABLE xr_responds")
        db.execute("UPDATE xr_meta SET value='1' WHERE key='views_version'")
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        meta = dict(db.execute("SELECT key, value FROM x_meta"))
        assert meta["views_version"] == "2"
        assert db.execute("SELECT * FROM x_responds").fetchall() == []


def test_the_page_holds_observation_code_only_with_observations() -> None:
    template = (
        "a\n// observed:begin\nobserved\n// observed:end\nb __SUBTITLE__ __DATA__"
    )
    plain = catalog_page.render(template, {"rows": [{}]}, "s")
    assert plain.startswith("a\nb ")
    assert "observed\n" in catalog_page.render(template, {"rows": [{"obs": []}]}, "s")


def observed_file(path: Path, run: str | None, *rows: tuple[str, ...]) -> None:
    head = "# run: %s\n" % run if run else ""
    path.write_text(head + HEADER + "".join("\t".join(r) + "\n" for r in rows))


def fields(
    image: str = "img",
    function: str = "0x10",
    cls: str = "derive",
    ms: str = "0.5",
    parameter: str = "Filter:Base",
) -> tuple[str, ...]:
    return (image, "frame+2=1", parameter, function, cls, ms, "1")


def read(tmp_path: Path) -> list[so.Row]:
    return so.read(
        tmp_path, {"img", "syx"}, "img", {0x10, 0x20}, {"Filter:Base"}, lambda _: None
    )


def test_the_newest_run_of_a_case_wins_and_a_file_without_a_date_is_oldest(
    tmp_path: Path,
) -> None:
    observed_file(tmp_path / "a.tsv", None, fields(function="0x20"))
    observed_file(tmp_path / "b.tsv", "2026-01-02", fields(cls="signal"))
    observed_file(tmp_path / "c.tsv", "2026-01-01", fields(cls="derive"))
    assert [(r.function, r.cls) for r in read(tmp_path)] == [(0x10, "signal")]


@pytest.mark.parametrize("other", [fields(cls="signal"), fields("img", "-", "none")])
def test_a_contradiction_within_the_newest_run_names_both_files(
    tmp_path: Path, other: tuple[str, ...]
) -> None:
    observed_file(tmp_path / "a.tsv", None, fields())
    observed_file(tmp_path / "b.tsv", None, other)
    with pytest.raises(FwError, match=r"[ab]\.tsv and .*[ab]\.tsv disagree"):
        read(tmp_path)


def test_one_run_under_both_hashes_appears_once(tmp_path: Path) -> None:
    observed_file(tmp_path / "a.tsv", None, fields("img"), fields("syx"))
    assert [r.image for r in read(tmp_path)] == ["img"]


def test_an_unknown_parameter_is_refused_with_the_nearest(tmp_path: Path) -> None:
    observed_file(tmp_path / "a.tsv", None, fields(parameter="Filter:Bass"))
    with pytest.raises(FwError, match="'Filter:Bass'.*'Filter:Base'"):
        read(tmp_path)


@pytest.mark.parametrize("cls", ["derive", "signal"])
def test_a_change_without_a_function_is_refused(tmp_path: Path, cls: str) -> None:
    observed_file(tmp_path / "a.tsv", None, fields(function="-", cls=cls))
    with pytest.raises(FwError, match="needs a function"):
        read(tmp_path)


def test_an_unmeasured_time_is_not_zero(tmp_path: Path) -> None:
    observed_file(tmp_path / "a.tsv", None, fields(ms="-"))
    (response,) = so.responses(read(tmp_path))
    assert response.first_ms is None and "ms" not in response.text()
