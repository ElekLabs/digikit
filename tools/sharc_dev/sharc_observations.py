"""sharc_observations.py: what was observed in the emulator: the files, their checks, the table and the
combined answer per function and parameter.

The files are local, `out/firmware/<release>/dsp/observed/*.tsv`, and are never committed: a rebuild of the
database reads them again. A first line `# run: 2026-12-29T07:11` may give the date of the run; a file
without it counts as the oldest. For the same case and parameter the rows of the newest run replace all older
ones; rows of that run that disagree are an error. Then comes the line of column names. One row says what one
parameter did to one function in one case:

    image     sha256 of the firmware file (or of the DSP image) that ran; rows of another image are ignored,
              the others are kept under the hash of the DSP image
    case      what was changed, for example `frame+1754=0x2000` (the frame byte offset orders the names)
    parameter `Page:Name` as in `frame_params`, several names of one word separated by a comma
    function  entry in hex, or `-` (only for none and pcm-only)
    class     take (copies the frame), derive (writes only values that then hold still), signal (writes values
              that keep changing), none or pcm-only (no function differs)
    first_ms  first difference in the run's window, or `-` when it was not measured
    words     number of words that differ

`take` rows say nothing about a function: the frame copy sees every parameter. A `none` row is kept as a fact of
its case ("no effect in this case"); it does not prove that nothing responds.

A function `derives` from a parameter when it did so in any case, else it changes the `signal`; `responses` is the
one place that decides. Working names made from these facts: sharc_working_names.py.
"""

from __future__ import annotations

import difflib
import re
import sqlite3
from collections.abc import Callable, Collection, Iterable, Sequence
from datetime import UTC, datetime
from pathlib import Path
from typing import NamedTuple

from tools.firmware.query_db import ROOT, FwError
from tools.patchkit.port_files import has_port, load_head

COLUMNS = ("image", "case", "parameter", "function", "class", "first_ms", "words")
CLASSES = ("take", "derive", "signal", "none", "pcm-only")
NO_EFFECT = ("none", "pcm-only")
RUN_LINE = "# run: "
# The classes that say what a parameter did to a function, and the word for it.
HOW = {"derive": "derives", "signal": "signal"}


class Observation(NamedTuple):
    image: str
    case: str
    parameter: str
    function: int | None
    cls: str
    first_ms: float | None
    words: int


def accepted_images(image: str, database_sha256: str) -> set[str]:
    """The hashes that mean "this firmware": of the DSP image, and of the release's file when the database
    holds the DSP image that the release declares."""
    out = {database_sha256} - {""}
    if has_port(image, Path(ROOT)):
        port = load_head(image, Path(ROOT))["port"]
        if database_sha256 and port.get("dsp_sha256") == database_sha256:
            out.add(port["syx_sha256"])
    return out


def _row(fields: Sequence[str]) -> Observation:
    image, case, parameter, function, cls, first_ms, words = fields
    if cls not in CLASSES:
        raise ValueError("unknown class %r" % cls)
    return Observation(
        image,
        case,
        parameter,
        None if function == "-" else int(function, 16),
        cls,
        None if first_ms == "-" else float(first_ms),
        int(words),
    )


def _file(path: Path) -> tuple[datetime, list[tuple[int, Observation]]]:
    """The run date and the numbered rows of one file."""
    lines = path.read_text().splitlines()
    date = datetime.min
    first = 1
    if lines and lines[0].startswith(RUN_LINE):
        try:
            date = datetime.fromisoformat(lines[0].removeprefix(RUN_LINE).strip())
        except ValueError as exc:
            raise FwError("%s:1: %s" % (path, exc)) from exc
        if date.tzinfo:
            date = date.astimezone(UTC).replace(tzinfo=None)
        lines, first = lines[1:], 2
    if not lines or tuple(lines[0].split("\t")) != COLUMNS:
        raise FwError("%s: the columns are not %s" % (path, " ".join(COLUMNS)))
    rows = []
    for number, line in enumerate(lines[1:], first + 1):
        try:
            row = _row(line.split("\t"))
        except ValueError as exc:
            raise FwError("%s:%d: %s" % (path, number, exc)) from exc
        if row.function is None and row.cls not in NO_EFFECT:
            raise FwError("%s:%d: %s needs a function" % (path, number, row.cls))
        rows.append((number, row))
    return date, rows


def _check_parameter(where: str, parameter: str, known: Collection[str]) -> None:
    for page, name in names_of(parameter):
        word = "%s:%s" % (page, name)
        if word not in known:
            near = difflib.get_close_matches(word, sorted(known), 1, 0.0)
            raise FwError(
                "%s: unknown parameter %r; the nearest known is %r"
                % (where, word, near[0] if near else None)
            )


def read(
    directory: Path,
    images: Collection[str],
    image: str,
    functions: Collection[int],
    parameters: Collection[str] | None,
    report: Callable[[str], None] = print,
) -> list[Observation]:
    """The rows of the files of `directory` that belong to `images`, under the one hash `image`, and name one
    of `functions`; sorted. `parameters` are the `Page:Name` of frame_params, None when there is no table."""
    # (case, parameter) -> run date and the rows of that date, each with its file
    cases: dict[tuple[str, str], tuple[datetime, list[tuple[Path, Observation]]]] = {}
    for path in sorted(directory.glob("*.tsv")):
        date, rows = _file(path)
        other = unknown = 0
        for number, row in rows:
            if row.image not in images:
                other += 1
                continue
            if parameters is not None:
                _check_parameter("%s:%d" % (path, number), row.parameter, parameters)
            key = (row.case, row.parameter)
            newest = cases.get(key)
            if newest is None or date > newest[0]:
                newest = cases[key] = (date, [])
            if date < newest[0]:
                continue
            # A row of no function still counts above: it replaces an older run.
            if row.function is not None and row.function not in functions:
                unknown += 1
            else:
                newest[1].append((path, row._replace(image=image)))
        if other:
            report("%s: ignored %d rows of another image" % (path, other))
        if unknown:
            report("%s: ignored %d rows that name no function" % (path, unknown))
    out: set[Observation] = set()
    for (case, parameter), (_date, group) in cases.items():
        _agree(case, parameter, group)
        out.update(row for _path, row in group)
    return sorted(out, key=order)


def _agree(
    case: str, parameter: str, group: Sequence[tuple[Path, Observation]]
) -> None:
    """One result per function, and none beside "no function differs"."""
    seen: dict[int | None, tuple[Path, Observation]] = {}
    for path, row in group:
        first_path, first = seen.setdefault(row.function, (path, row))
        silent = next((p for p, r in group if r.cls in NO_EFFECT), None)
        if first != row or (silent and row.cls not in NO_EFFECT):
            raise FwError(
                "%s and %s disagree on %s, %s"
                % (silent or first_path, path, case, parameter)
            )


def case_offset(case: str) -> int | None:
    """The frame byte offset that a case changes, when it names one."""
    found = re.match(r"frame\+(\d+)=", case)
    return int(found.group(1)) if found else None


def order(row: Observation) -> tuple:
    offset = case_offset(row.case)
    return (
        offset is None,
        offset or 0,
        row.parameter,
        row.case,
        row.function or 0,
        row.cls,
        row.first_ms or 0.0,
        row.words,
        row.image,
    )


def write(db: sqlite3.Connection, rows: Sequence[Observation]) -> None:
    """The table `observed`; with no rows it does not exist."""
    db.execute("DROP TABLE IF EXISTS observed")
    if not rows:
        return
    db.execute(
        "CREATE TABLE observed (image TEXT, case_name TEXT, parameter TEXT, "
        "function_sw INTEGER, class TEXT, first_ms REAL, words INTEGER)"
    )
    db.executemany("INSERT INTO observed VALUES (?,?,?,?,?,?,?)", rows)


def load(db: sqlite3.Connection) -> list[Observation]:
    query = (
        "SELECT image, case_name, parameter, function_sw, class, first_ms, words "
        "FROM observed"
    )
    return sorted((Observation(*r) for r in db.execute(query)), key=order)


def names_of(parameter: str) -> list[tuple[str, str]]:
    """(page, name) of each name of a frame word."""
    out = []
    for part in parameter.split(","):
        page, _, name = part.partition(":")
        out.append((page, name))
    return out


def _words(parameter: str) -> str:
    """Every name of a word, so that a search finds each: "Sample/Slice Tune"."""
    pages: dict[str, list[str]] = {}
    for page, name in names_of(parameter):
        pages.setdefault(name, []).append(page)
    return ", ".join(
        n if len(p) == 1 and n.startswith(p[0] + " ") else "%s %s" % ("/".join(p), n)
        for n, p in pages.items()
    )


class Response(NamedTuple):
    """What one parameter did to one function, over all its cases."""

    function: int
    parameter: str  # the key that `keys` of `responses` gave
    how: str  # derives, else signal
    first_ms: float | None  # of the deciding cases; None: not measured
    cases: tuple[str, ...]  # every case that showed it
    deciding: tuple[str, ...]  # the cases that showed `how`


def responses(
    rows: Iterable[Observation],
    keys: Callable[[Observation], Iterable[str]] = lambda row: (row.parameter,),
) -> list[Response]:
    """One per function and key of a parameter, by function and then frame order."""
    found: dict[tuple[int, str], list[Observation]] = {}
    for row in sorted(rows, key=order):
        if row.cls in HOW and row.function is not None:
            for key in keys(row):
                found.setdefault((row.function, key), []).append(row)
    out = []
    for (function, key), group in found.items():
        derives = [r for r in group if r.cls == "derive"]
        best = derives or group
        out.append(
            Response(
                function,
                key,
                HOW[best[0].cls],
                min((r.first_ms for r in best if r.first_ms is not None), default=None),
                tuple(dict.fromkeys(r.case for r in group)),
                tuple(dict.fromkeys(r.case for r in best)),
            )
        )
    return sorted(out, key=lambda r: r.function)


def describe(response: Response) -> tuple[str, str]:
    """(text, ref) of a response whose key is the observed parameter."""
    did = "derives state" if response.how == "derives" else "changes the signal"
    after = (
        "" if response.first_ms is None else ", first after %.3f ms" % response.first_ms
    )
    return (
        "responds to %s: %s%s" % (_words(response.parameter), did, after),
        "observed, case " + ", ".join(response.deciding),
    )


def no_effects(rows: Iterable[Observation]) -> list[tuple[str, str]]:
    """(text, ref) of each case in which no function differed."""
    out = []
    for row in sorted(rows, key=order):
        if row.cls in NO_EFFECT:
            what = "only the sound differs" if row.cls == "pcm-only" else "no effect"
            out.append(
                (
                    "%s: %s in this case; not proof that nothing responds to it"
                    % (_words(row.parameter), what),
                    "observed, case " + row.case,
                )
            )
    return out
