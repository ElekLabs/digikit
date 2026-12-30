"""sharc_names.py: the name or description a SHARC function has, and where it comes from.

A hand-read name says how a function works, an observation says what for. Both stay facts: the observed name is
kept beside the one that wins (sharc_working_names.py). Best first (`ORDER` is the one place that orders them):

    port     a declared `dsp.*.fn.*` anchor of ports/ at the function's entry
    finding  read by hand and written down: tools/sharc_dev/names/<image>.toml, with the finding
    observed the parameters it was seen to derive state from in the emulator; then, also `observed`, such a name
             of the function of the paired device that matches strictly
    rule     the decoder's label (tools/sharc_dev/sharcinv.py)

The authoring notes name nothing: AI wrote them (sharc_ai_notes.py).

The catalog keeps the winner in its `known_*` columns and in the table `function_names`, which Workbench and the
address map of the profiler read. There a name that is a guess (reader_views.mark_of) starts with `~` (`symbol_name`). Everything is rebuilt from these sources; none of them is a generated file.
"""

from __future__ import annotations

import os
import sqlite3
import tomllib
from collections.abc import Mapping, Sequence
from typing import NamedTuple

from tools.firmware import reader_views

SOURCES = ("port", "finding", "observed", "rule")
ORDER = ("port", "finding", "observed", "observed paired", "rule")
# The sources that readers of the views know by another word.
_VIEW_SOURCES = {"port": "declared"}
NAMES_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "names")
UNLABELLED = "unclassified/mixed"


class Name(NamedTuple):
    name: str
    source: str
    ref: str  # finding, or what declares it
    mark: str
    text: str  # the description
    carried_from: tuple[str, int] | None = None  # (release, entry) it was taken from


def rank(name: Name) -> int:
    """Place of a name in ORDER."""
    tier = name.source
    if tier == "observed" and name.carried_from:
        tier = "observed paired"
    return ORDER.index(tier)


def view_source(source: str) -> str:
    """The name_source of the reader views."""
    return _VIEW_SOURCES.get(source, source)


def choose(candidates: Sequence[Mapping[int, Name]]) -> dict[int, Name]:
    """Per function, the name that comes first in ORDER."""
    out: dict[int, Name] = {}
    every = [(entry, name) for found in candidates for entry, name in found.items()]
    for entry, name in sorted(every, key=lambda x: (x[0], rank(x[1]))):
        out.setdefault(entry, name)
    return out


def port_names(
    anchors: Mapping[int, Sequence[tuple[str, int, str, str]]],
) -> dict[int, Name]:
    """From (name, site, mark, doc) anchors by function: a `.fn.` anchor at the entry names it."""
    out = {}
    for entry, group in anchors.items():
        own = sorted(a for a in group if a[1] == entry and ".fn." in a[0])
        if own:
            name, _site, mark, doc = own[0]
            out[entry] = Name(name, "port", "declared anchor", mark, doc)
    return out


def finding_names(image: str, directory: str = NAMES_DIR) -> dict[int, Name]:
    path = os.path.join(directory, image + ".toml")
    if not os.path.exists(path):
        return {}
    with open(path, "rb") as f:
        return {
            row["addr"]: Name(
                row["name"], "finding", row["finding"], row["mark"], row["text"]
            )
            for row in tomllib.load(f).get("function", [])
        }


def observed_on_peer(
    pair: Mapping[int, tuple[int, str]], peer_names: Mapping[int, Name], peer: str
) -> dict[int, Name]:
    """Observed names of `peer` for the functions that match strictly (equal and unique relocation hash)."""
    return {
        entry: peer_names[other]._replace(
            ref="%s 0x%06x, observed" % (peer, other), carried_from=(peer, other)
        )
        for entry, (other, method) in pair.items()
        if method == "strict" and other in peer_names
    }


def rule_names(labels: Mapping[int, str]) -> dict[int, Name]:
    return {
        entry: Name(label, "rule", "sharcinv", "O", "")
        for entry, label in labels.items()
        if label and label != UNLABELLED
    }


def symbol_name(entry: int, name: Name) -> str:
    """The name Workbench and the profiler show: bare when it is sure, else after `~`.
    A rule label is shared by many functions, so it keeps the address."""
    if reader_views.mark_of(view_source(name.source), name.mark) == "sure":
        return name.name
    if name.source == "rule":
        return "~FUN_%06x (%s)" % (entry, name.name)
    return "~" + name.name


def write_origins(
    db: sqlite3.Connection, image: str, names: Mapping[int, Name]
) -> None:
    """The table `name_origins`: where each winning name was carried from."""
    db.execute("DROP TABLE IF EXISTS name_origins")
    db.execute(
        "CREATE TABLE name_origins (image TEXT, function_sw INTEGER, "
        "carried_from_release TEXT, carried_from_entry INTEGER)"
    )
    db.executemany(
        "INSERT INTO name_origins VALUES (?,?,?,?)",
        (
            (image, entry, *n.carried_from)
            for entry, n in sorted(names.items())
            if n.carried_from
        ),
    )
