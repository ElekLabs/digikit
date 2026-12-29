"""Observed files and the combined answer of tools/sharc_dev/sharc_observations.py, on made-up data."""

from pathlib import Path

import pytest

from tools.firmware.query_db import FwError
from tools.sharc_dev import sharc_observations as so

HEADER = "\t".join(so.COLUMNS) + "\n"


def write_file(path: Path, run: str | None, *rows: tuple[str, ...]) -> None:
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


def read(tmp_path: Path, report=lambda _: None) -> list[so.Observation]:
    return so.read(
        tmp_path, {"img", "syx"}, "img", {0x10, 0x20}, {"Filter:Base"}, report
    )


def test_rows_of_another_image_or_of_no_function_are_reported_and_left_out(
    tmp_path: Path,
) -> None:
    write_file(
        tmp_path / "a.tsv", None, fields(), fields("old"), fields(function="0x99")
    )
    said: list[str] = []
    assert [(r.image, r.function) for r in read(tmp_path, said.append)] == [
        ("img", 0x10)
    ]
    assert [s.split(": ")[1] for s in said] == [
        "ignored 1 rows of another image",
        "ignored 1 rows that name no function",
    ]


@pytest.mark.parametrize(
    "text, why",
    [
        ("other\theader\n", "columns"),
        (HEADER + "too\tshort\n", ":2:"),
        ("# run: yesterday\n" + HEADER, ":1:"),
    ],
)
def test_a_malformed_file_is_an_error(tmp_path: Path, text: str, why: str) -> None:
    (tmp_path / "a.tsv").write_text(text)
    with pytest.raises(FwError, match=why):
        read(tmp_path)


@pytest.mark.parametrize(
    "row, why",
    [
        (fields(parameter="Filter:Bass"), "'Filter:Bass'.*'Filter:Base'"),
        (fields(function="-", cls="derive"), "needs a function"),
        (fields(function="-", cls="signal"), "needs a function"),
        (fields(cls="other"), "unknown class"),
    ],
)
def test_a_row_that_cannot_be_true_is_refused(
    tmp_path: Path, row: tuple[str, ...], why: str
) -> None:
    write_file(tmp_path / "a.tsv", None, row)
    with pytest.raises(FwError, match=why):
        read(tmp_path)


def test_the_newest_run_of_a_case_wins_and_a_file_without_a_date_is_oldest(
    tmp_path: Path,
) -> None:
    write_file(tmp_path / "a.tsv", None, fields(function="0x20"))
    write_file(tmp_path / "b.tsv", "2026-01-02", fields(cls="signal"))
    write_file(tmp_path / "c.tsv", "2026-01-01", fields(cls="derive"))
    assert [(r.function, r.cls) for r in read(tmp_path)] == [(0x10, "signal")]


@pytest.mark.parametrize("other", [fields(cls="signal"), fields("img", "-", "none")])
def test_a_contradiction_within_the_newest_run_names_both_files(
    tmp_path: Path, other: tuple[str, ...]
) -> None:
    write_file(tmp_path / "a.tsv", None, fields())
    write_file(tmp_path / "b.tsv", None, other)
    with pytest.raises(FwError, match=r"[ab]\.tsv and .*[ab]\.tsv disagree"):
        read(tmp_path)


def test_one_run_under_both_hashes_appears_once(tmp_path: Path) -> None:
    write_file(tmp_path / "a.tsv", None, fields("img"), fields("syx"))
    assert [r.image for r in read(tmp_path)] == ["img"]


def seen(case: str, cls: str, ms: float | None) -> so.Observation:
    return so.Observation("img", case, "Filter:Base", 16, cls, ms, 1)


@pytest.mark.parametrize(
    "cases, how, first_ms, deciding",
    [
        ([("a", "signal", 0.5)], "signal", 0.5, ("a",)),
        ([("a", "signal", 0.1), ("b", "derive", 0.7)], "derives", 0.7, ("b",)),
        ([("a", "derive", 0.7), ("b", "derive", 0.2)], "derives", 0.2, ("a", "b")),
        ([("a", "derive", None)], "derives", None, ("a",)),
        ([("a", "signal", None), ("b", "signal", 0.3)], "signal", 0.3, ("a", "b")),
    ],
)
def test_the_cases_of_a_function_and_parameter_give_one_answer(
    cases: list[tuple], how: str, first_ms: float | None, deciding: tuple[str, ...]
) -> None:
    (response,) = so.responses(seen(*case) for case in cases)
    assert (response.how, response.first_ms, response.deciding) == (
        how,
        first_ms,
        deciding,
    )
    assert response.cases == tuple(case for case, *_ in cases)


def test_copies_and_silent_cases_are_no_response() -> None:
    assert so.responses([seen("a", "take", 0.1)]) == []


def test_an_unmeasured_time_is_not_shown_as_zero() -> None:
    (response,) = so.responses([seen("a", "derive", None)])
    assert so.describe(response)[0] == "responds to Filter Base: derives state"


def test_a_case_without_effect_is_a_fact_that_proves_nothing() -> None:
    row = so.Observation("img", "frame+6=1", "Delay:Delay Time", None, "none", None, 0)
    assert so.no_effects([row]) == [
        (
            "Delay Time: no effect in this case; not proof that nothing responds to it",
            "observed, case frame+6=1",
        )
    ]
