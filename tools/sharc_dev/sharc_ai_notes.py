"""sharc_ai_notes.py: the authoring notes of SHARC functions.

They were written by AI and nothing checked them, so a note names no function (sharc_names.py): it is kept as
evidence of a kind of its own, `ai_note`, and a reader says what it is. A function has the note that was written
for its image, else the note of an older image (NOTES_FROM) whose function has the same relocation hash, one to
one. The table `ai_notes` keeps them for the reader views.
"""

from __future__ import annotations

import os
import sqlite3
from collections.abc import Mapping, Sequence
from contextlib import closing
from typing import Any, NamedTuple

from tools.firmware.artifacts import database_path
from tools.firmware.query_db import SHARC_DIR, _has, open_ro

# The image whose notes are carried to an image, by relocation hash.
NOTES_FROM = {"dt2-1.17": "dt2-1.16", "dn2-1.12": "dt2-1.16"}


class AiNote(NamedTuple):
    role: str
    summary: str
    confidence: str  # as the author gave it
    release: str  # the image the note was written for, and the function there
    entry: int


def own(image: str, notes: Mapping[int, Sequence[Any]]) -> dict[int, AiNote]:
    """From note records (function, role, summary, reads, writes, confidence, ...) of `image`."""
    return {
        entry: AiNote(row[1] or "", row[2] or "", row[5] or "", image, entry)
        for entry, row in notes.items()
        if row[1] or row[2]
    }


def carried(
    notes: Mapping[int, Sequence[Any]],
    old_hashes: Mapping[int, str],
    hashes: Mapping[int, str],
    old_image: str,
) -> dict[int, AiNote]:
    """Notes of `old_image` for the one function with the same hash, when the hash is unique on both."""

    def unique(table: Mapping[int, str]) -> dict[str, int]:
        found: dict[str, list[int]] = {}
        for entry, value in table.items():
            found.setdefault(value, []).append(entry)
        return {h: e[0] for h, e in found.items() if len(e) == 1}

    old, new = unique(old_hashes), unique(hashes)
    written = own(old_image, notes)
    return {
        new[value]: written[entry]
        for value, entry in old.items()
        if entry in written and value in new
    }


def of_image(
    image: str, notes: Mapping[int, Sequence[Any]], hashes: Mapping[int, str]
) -> dict[int, AiNote]:
    """Per function of `image`; `notes` are its own records. An older image without databases carries none."""
    return {**_carried_from(image, hashes), **own(image, notes)}


def _carried_from(image: str, hashes: Mapping[int, str]) -> dict[int, AiNote]:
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
    return carried(notes, old_hashes, hashes, old)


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


def write(db: sqlite3.Connection, image: str, notes: Mapping[int, AiNote]) -> None:
    """The table `ai_notes` of `image`."""
    db.execute("DROP TABLE IF EXISTS ai_notes")
    db.execute(
        "CREATE TABLE ai_notes (image TEXT, function_sw INTEGER, role TEXT, "
        "summary TEXT, confidence TEXT, release TEXT, release_sw INTEGER)"
    )
    db.executemany(
        "INSERT INTO ai_notes VALUES (?,?,?,?,?,?,?)",
        ((image, entry, *note) for entry, note in sorted(notes.items())),
    )
