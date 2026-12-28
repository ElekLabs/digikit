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
    rows = so.read(tmp_path, {"img"}, {0x10}, said.append)
    assert [(r.image, r.function) for r in rows] == [("img", 0x10)]
    assert [s.split(": ")[1] for s in said] == [
        "ignored 1 rows of another image",
        "ignored 1 rows that name no function",
    ]


@pytest.mark.parametrize("text", ["other\theader\n", HEADER + "too\tshort\n"])
def test_a_malformed_file_is_an_error(tmp_path: Path, text: str) -> None:
    (tmp_path / "a.tsv").write_text(text)
    with pytest.raises(FwError):
        so.read(tmp_path, {"img"}, {0x10})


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


def test_observed_ranks_below_what_was_read_and_above_what_was_guessed() -> None:
    def name(source: str) -> sn.Name:
        return sn.Name(source, source, "", "D", "")

    for better in ("port", "finding", "note"):
        assert sn.choose([{1: name("observed")}, {1: name(better)}])[1].source == better
    for worse in ("carried", "rule"):
        assert (
            sn.choose([{1: name(worse)}, {1: name("observed")}])[1].source == "observed"
        )


def test_a_name_is_carried_over_a_strict_pair_only() -> None:
    peer = {0x100: sn.Name("filter: derives base", "observed", "", "D", "")}
    carried = sn.carried_pairs(
        {0x10: (0x100, "strict"), 0x20: (0x100, "shape")}, peer, "dt2-0"
    )
    assert carried == {
        0x10: sn.Name(
            "filter: derives base", "carried", "dt2-0 0x000100, observed", "D", ""
        )
    }


def test_a_case_without_effect_is_a_fact_that_proves_nothing() -> None:
    rows = [row("frame+6=1", "Delay:Delay Time", None, "none")]
    assert so.no_effects(rows) == [
        (
            "Delay Delay Time: no effect in this case; not proof that nothing responds to it",
            "observed, case frame+6=1",
        )
    ]
    assert so.responses(rows) == [] and so.working_names(rows) == {}


def test_the_views_show_what_a_function_responds_to(tmp_path: Path) -> None:
    path = tmp_path / "firmware.sqlite"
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
        for offset, name in ((2, "Resonance"), (4, "Base")):
            db.execute(
                "INSERT INTO frame_params VALUES ('img', ?, 'Filter', ?, '', 'track', ?)",
                (offset, name, offset),
            )
        db.execute("INSERT INTO param_reads VALUES ('img', 16, 2, 17)")
        so.write(
            db,
            [
                row("frame+2=1", "Filter:Resonance", 16, "signal"),
                row("frame+2=2", "Filter:Resonance", 16, "derive"),
                row("frame+4=1", "Filter:Base", 16, "signal"),
                row("frame+4=2", "Filter:Base", None, "none"),
            ],
        )
    add_reader_views.add(str(path))
    with closing(sqlite3.connect(path)) as db:
        reads = db.execute("SELECT parameter_id, how FROM x_reads").fetchall()
        assert sorted(reads) == [
            ("Filter/Base@4", "signal"),
            ("Filter/Resonance@2", "derives"),
            ("Filter/Resonance@2", "direct load of its frame word"),
        ]
        evidence = db.execute(
            "SELECT entry, text FROM x_evidence WHERE kind='observed'"
        ).fetchall()
        assert (
            16,
            "responds to Filter Resonance: derives state, first after 0.500 ms",
        ) in evidence
        assert [entry for entry, _t in evidence].count(None) == 1


def test_the_page_holds_observation_code_only_with_observations() -> None:
    template = (
        "a\n// observed:begin\nobserved\n// observed:end\nb __SUBTITLE__ __DATA__"
    )
    plain = catalog_page.render(template, {"rows": [{}]}, "s")
    assert plain.startswith("a\nb ")
    assert "observed\n" in catalog_page.render(template, {"rows": [{"obs": []}]}, "s")
