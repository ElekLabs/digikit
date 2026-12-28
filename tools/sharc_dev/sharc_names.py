"""sharc_names.py: the name or description a SHARC function has, and where it comes from.

A hand-read name says how a function works, an observation says what for. Best first (`ORDER` is the one
place that orders them):

    port     a declared `dsp.*.fn.*` anchor of ports/ at the function's entry
    finding  read by hand and written down: tools/sharc_dev/names/<image>.toml, with the finding
    note     an authoring note of this image (function_notes, <image>.notes.sqlite)
    carried  an authoring note of an older image whose function has the same relocation hash, one to one,
             with high or medium confidence
    observed the parameters it was seen to derive state from in the emulator (sharc_observed.py); then, as
             source `carried`, the observed name of the function of the paired device that matches strictly
    carried  such a note with another confidence
    rule     the decoder's label (tools/sharc_dev/sharcinv.py)

When a carried note wins over an observation, its description also says what was observed.

The catalog keeps the winner in its `known_*` columns and in the table `function_names`, which Workbench and the
address map of the profiler read. There a name that is no declared or checked one starts with `~` (`symbol_name`). Everything is rebuilt from these sources; none of them is a generated file.
"""

from __future__ import annotations

import os
import sqlite3
import tomllib
from collections.abc import Mapping, Sequence
from contextlib import closing
from typing import Any, NamedTuple

from tools.firmware.artifacts import database_path
from tools.firmware.query_db import SHARC_DIR, _has, open_ro

SOURCES = ("port", "finding", "note", "carried", "observed", "rule")
ORDER = (
    "port",
    "finding",
    "note",
    "carried",
    "observed",
    "carried observed",
    "carried low",
    "rule",
)
TRUSTED = frozenset({"high", "medium"})  # confidences that outrank an observation
OBSERVED = "observed"  # the confidence of a name that was carried from an observation
NAMES_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "names")
# The image whose notes are carried to an image, by relocation hash.
NOTES_FROM = {"dt2-1.17": "dt2-1.16", "dn2-1.12": "dt2-1.16"}
UNLABELLED = "unclassified/mixed"


class Name(NamedTuple):
    name: str
    source: str
    ref: str  # finding, anchor mark, or the note's confidence
    mark: str
    text: str  # the description
    confidence: str = ""  # of a carried name: of its note, or OBSERVED


def rank(name: Name) -> int:
    """Place of a name in ORDER."""
    tier = name.source
    if tier == "carried":
        if name.confidence == OBSERVED:
            tier = "carried observed"
        elif name.confidence not in TRUSTED:
            tier = "carried low"
    return ORDER.index(tier)


def choose(candidates: Sequence[Mapping[int, Name]]) -> dict[int, Name]:
    """Per function, the name that comes first in ORDER. A carried note also says what was observed."""
    out: dict[int, Name] = {}
    every = [(entry, name) for found in candidates for entry, name in found.items()]
    every.sort(key=lambda x: (x[0], rank(x[1])))
    for entry, name in every:
        out.setdefault(entry, name)
    for entry, name in every:
        won = out[entry]
        if (
            (name.source == "observed" or name.confidence == OBSERVED)
            and won.source == "carried"
            and won.confidence != OBSERVED
            and "Observed: " not in won.text
        ):
            text = " ".join(filter(None, (won.text, "Observed: %s." % name.name)))
            out[entry] = won._replace(text=text)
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


def note_names(notes: Mapping[int, Sequence[Any]]) -> dict[int, Name]:
    """From note records (function, role, summary, reads, writes, confidence, ...)."""
    return {
        entry: Name(row[1], "note", row[5] or "", "O", row[2] or "")
        for entry, row in notes.items()
        if row[1]
    }


def carried_names(
    notes: Mapping[int, Sequence[Any]],
    old_hashes: Mapping[int, str],
    hashes: Mapping[int, str],
    old_image: str,
) -> dict[int, Name]:
    """Notes of `old_image` moved to the one function with the same hash, when the hash is unique on both."""

    def unique(table: Mapping[int, str]) -> dict[str, int]:
        found: dict[str, list[int]] = {}
        for entry, value in table.items():
            found.setdefault(value, []).append(entry)
        return {h: e[0] for h, e in found.items() if len(e) == 1}

    old, new = unique(old_hashes), unique(hashes)
    out = {}
    for value, entry in old.items():
        row = notes.get(entry)
        if row and row[1] and value in new:
            out[new[value]] = Name(
                row[1],
                "carried",
                "%s 0x%06x, confidence %s" % (old_image, entry, row[5] or "?"),
                "O",
                row[2] or "",
                row[5] or "",
            )
    return out


def carried_pairs(
    pair: Mapping[int, tuple[int, str]], peer_names: Mapping[int, Name], peer: str
) -> dict[int, Name]:
    """Names of `peer` moved to the functions that match strictly (equal and unique relocation hash)."""
    return {
        entry: Name(
            peer_names[other].name,
            "carried",
            "%s 0x%06x, %s" % (peer, other, peer_names[other].source),
            peer_names[other].mark,
            "",
            OBSERVED,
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


def carried_from(image: str, hashes: Mapping[int, str]) -> dict[int, Name]:
    """carried_names from the databases of NOTES_FROM; empty when the image has none."""
    old = NOTES_FROM.get(image)
    if old is None:
        return {}
    database = database_path(old, "sharc", SHARC_DIR)
    notes_path = os.path.join(SHARC_DIR, old + ".notes.sqlite")
    if not (os.path.exists(database) and os.path.exists(notes_path)):
        return {}
    with closing(open_ro(database)) as db:
        old_hashes = dict(
            db.execute(
                "SELECT entry_sw, reloc_hash FROM func_hash WHERE image=?", (old,)
            )
        )
    with closing(open_ro(notes_path)) as db:
        notes = _note_rows(db, old)
    return carried_names(notes, old_hashes, hashes, old)


def _note_rows(db: sqlite3.Connection, image: str) -> dict[int, Sequence[Any]]:
    if not _has(db, "notes"):
        return {}
    return {
        row[0]: row
        for row in db.execute(
            "SELECT function_sw, role, summary, reads, writes, confidence FROM notes "
            "WHERE image=?",
            (image,),
        )
    }


def symbol_name(entry: int, name: Name) -> str:
    """The name Workbench and the profiler show: bare for a declaration or a finding, else after `~`.
    A rule label is shared by many functions, so it keeps the address."""
    if name.source in ("port", "finding"):
        return name.name
    if name.source == "rule":
        return "~FUN_%06x (%s)" % (entry, name.name)
    return "~" + name.name
