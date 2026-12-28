"""sharc_working_names.py: the working name of a function, from the parameters it was seen to derive state from
(source `observed`, sharc_names.py), and the table `observed_names` that keeps it beside the name that wins.

A name comes from the first rule that fits. A function that only changes the signal gets no name.

    parameters derived from          name (Workbench adds `~`)
    one page                         filter: derives frequency, resonance, type +2
    pages of one kind (PAGE_KINDS)   fx: derives depth, speed +3
    MANY parameters or more          derives many parameters (15)
    else                             derives from several pages (2)
"""

from __future__ import annotations

import sqlite3
from collections.abc import Iterable, Mapping, Sequence

from tools.firmware.query_db import _has
from tools.sharc_dev.sharc_names import Name
from tools.sharc_dev.sharc_observations import Observation, names_of, order

# The naming rules' numbers and words; the rules are the table above.
PAGE_KINDS = {
    **dict.fromkeys(("Chorus", "Delay", "Reverb", "FX"), "fx"),
    **dict.fromkeys(
        ("Sample", "Slice", "MSlice", "Repitch", "Stretch", "Werp", "Bank", "Slot"),
        "source",
    ),
}
MANY = 4
MAX_NAME = 46  # with the `~` of a symbol: under 48 characters
# Of the names that one frame word has, the one that a working name uses; else the first.
PREFERRED = ("Resonance", "Filter Type", "Mix Volume")


def _label(parameter: str) -> str:
    """The one short word of a frame word in a name: "resonance", "type"."""
    found = names_of(parameter)
    names = [n for _p, n in found]
    name = next((n for n in PREFERRED if n in names), names[0])
    for page, _n in found:
        name = name.removeprefix(page + " ")
    return name.lower().rstrip(".")


def _scoped(scope: str, labels: Sequence[str]) -> str:
    """As many labels as fit, then how many are left out."""
    head = "%s: derives " % scope
    for shown in range(len(labels), 0, -1):
        rest = len(labels) - shown
        text = head + ", ".join(labels[:shown]) + (" +%d" % rest if rest else "")
        if len(text) <= MAX_NAME:
            return text
    return text[:MAX_NAME]


def working_name(parameters: Sequence[str]) -> str:
    """The name of a function that derives from these frame words (in frame order)."""
    pages = {page for p in parameters for page, _n in names_of(p)}
    if len(pages) == 1:
        scope = next(iter(pages)).lower()
    else:
        kinds = {PAGE_KINDS.get(page) for page in pages}
        kind = next(iter(kinds)) if len(kinds) == 1 else None
        if kind is None:
            if len(parameters) >= MANY:
                return "derives many parameters (%d)" % len(parameters)
            return "derives from several pages (%d)" % len(parameters)
        scope = kind
    return _scoped(scope, list(dict.fromkeys(_label(p) for p in parameters)))


def working_names(rows: Iterable[Observation]) -> dict[int, Name]:
    """Per function that derives state from a parameter, its working name."""
    derived: dict[int, dict[str, None]] = {}
    for row in sorted(rows, key=order):
        if row.cls == "derive" and row.function is not None:
            derived.setdefault(row.function, {})[row.parameter] = None
    return {
        entry: Name(
            working_name(list(parameters)),
            "observed",
            "parameters it derives from: %d" % len(parameters),
            "D",
            "",
        )
        for entry, parameters in derived.items()
    }


def write(db: sqlite3.Connection, image: str, names: Mapping[int, Name]) -> None:
    """The table `observed_names`: every function with an observed name, also where another name wins. With no
    name it does not exist."""
    db.execute("DROP TABLE IF EXISTS observed_names")
    if not names:
        return
    db.execute(
        "CREATE TABLE observed_names (image TEXT, function_sw INTEGER, name TEXT, "
        "carried_from_release TEXT, carried_from_entry INTEGER)"
    )
    db.executemany(
        "INSERT INTO observed_names VALUES (?,?,?,?,?)",
        (
            (image, entry, n.name, *(n.carried_from or (None, None)))
            for entry, n in sorted(names.items())
        ),
    )


def beside_the_name(db: sqlite3.Connection) -> dict[int, tuple[str, str]]:
    """(text, ref) of the observed name of each function that has another name: the one place that joins an
    observation to a name for display."""
    if not (_has(db, "observed_names") and _has(db, "catalog")):
        return {}
    return {
        entry: (
            "observed name: " + name,
            "observed"
            if release is None
            else "observed, carried from %s 0x%06x" % (release, at),
        )
        for entry, name, release, at in db.execute(
            "SELECT o.function_sw, o.name, o.carried_from_release, o.carried_from_entry "
            "FROM observed_names o JOIN catalog c ON c.addr=o.function_sw "
            "WHERE c.name_source IS NOT 'observed' ORDER BY o.function_sw"
        )
    }
