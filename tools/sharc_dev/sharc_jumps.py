"""sharc_jumps.py: what each indirect jump of a SHARC image is.

`return`: the compiler's return jump, `(M14, I12)` (docs/findings/53-stock-dsp-shape.md). `table`: the target comes
from a table at a known address, and a compare before it gives the number of entries. `unknown`: everything else.
Nothing is guessed: a table without a bound, or with an entry that is no instruction, stays unknown.

Writes the table `indirect_jumps` and rewrites the `edges` rows of the sites it resolves. Both come from the `insn`
table, so a second run gives the same rows.
"""

from __future__ import annotations

import json
import re
import sqlite3
from collections.abc import Iterable, Mapping, Sequence
from typing import Any, NamedTuple

from tools.sharc_dev import sharcinv
from tools.sharc_dev.sharc_core.encoding import UREG_CODES
from tools.sharc_dev.sharc_core.memory import _dm_read
from tools.sharc_dev.sharc_core.state import State
from tools.sharc_dev.sharc_core.values import Affine, Const

# How far back the table load, the compare and the return load may be, in instructions.
WINDOW = 14
MAX_ENTRIES = 256
INDIRECT_FORMS = ("9a_abs", "9b_abs")
RETURN_NOTE = "return through (M14, I12)"
# The edges this module owns: the decoder's indirect jumps, and what an earlier run made of them.
OWN_EDGES = "(kind='indirect' OR note='%s' OR note LIKE 'table %%')" % RETURN_NOTE


class Line(NamedTuple):
    sw: int
    text: str
    before: Mapping[int, Any]  # ureg code -> value


class Site(NamedTuple):
    sw: int
    function: int | None  # None outside any function
    kind: str  # return, jump, call
    table: int | None = None
    targets: tuple[int, ...] = ()


def constant(line: Line, register: str) -> int | None:
    value = line.before.get(UREG_CODES[register])
    if isinstance(value, Const):
        return value.value
    if isinstance(value, Affine) and not value.terms:
        return value.constant
    return None


def is_return(register: str, modifier: str, earlier: Sequence[Line]) -> bool:
    """`(M14, I12)`, unless I12 was last loaded from somewhere that is not the frame."""
    if (register, modifier) != ("I12", "M14"):
        return False
    for line in reversed(earlier[-WINDOW:]):
        found = re.search(r"\bI12 = DM\((I\d+),", line.text)
        if found:
            return found.group(1) == "I6"
    return True


def bound(index: str, earlier: Sequence[Line]) -> int | None:
    """Number of table entries: `index` is compared with a constant and the code leaves when it is past it."""
    for n in range(len(earlier) - 1, max(-1, len(earlier) - WINDOW), -1):
        line = earlier[n]
        following = " ".join(x.text for x in earlier[n + 1 : n + 3])
        compare = re.search(r"\bcompu?\(%s, (R\d+)\)" % index, line.text)
        if compare:
            limit = constant(line, compare.group(1))
            branch = re.search(r"JUMP IF (GE|GT)\b", following)
            if limit is None or not branch:
                return None
            return limit + (branch.group(1) == "GT")
        shift = re.search(r"\blshift\(%s, -(\d+)\)" % index, line.text)
        if shift and "JUMP IF NOT SZ" in following:
            return 1 << int(shift.group(1))
        if re.match(r"%s = " % index, line.text):
            return None
    return None


def table_of(register: str, earlier: Sequence[Line]) -> tuple[int, int] | None:
    """(table address, entry count) of the target register, or None."""
    for n in range(len(earlier) - 1, max(-1, len(earlier) - WINDOW), -1):
        line = earlier[n]
        if not re.search(r"\b%s = " % register, line.text):
            continue
        load = re.search(r"\b%s = DM\((I\d+), (M\d+)\) u=0" % register, line.text)
        if not load:
            return None
        base = constant(line, load.group(1))
        if base is None:
            return None
        index = load.group(2)
        for m in range(n - 1, max(-1, n - WINDOW), -1):
            moved = re.search(r"\b%s = (R\d+)\b" % index, earlier[m].text)
            if moved:
                index = moved.group(1)
                break
        count = bound(index, earlier[:n])
        if count is None or not 0 < count <= MAX_ENTRIES:
            return None
        return base, count
    return None


def classify(
    sw: int,
    function: int | None,
    fields: Mapping[str, Any],
    call: bool,
    earlier: Sequence[Line],
    word: Any,
    code: Any,
) -> Site:
    """One indirect jump site. `word(address)` reads the image, `code` holds the instruction addresses."""
    register, modifier = "I%d" % (8 + fields["pmi"]), "M%d" % (8 + fields["pmm"])
    if is_return(register, modifier, earlier):
        return Site(sw, function, "return")
    kind = "call" if call else "jump"
    found = table_of(register, earlier)
    if found is None:
        return Site(sw, function, kind)
    base, count = found
    targets = [word(base + 4 * i) for i in range(count)]
    if any(t is None or t not in code for t in targets):
        return Site(sw, function, kind)
    return Site(sw, function, kind, base, tuple(targets))


def sites(
    db: sqlite3.Connection, image: str, memory: Any, before: Mapping[int, Any]
) -> list[Site]:
    """Every indirect jump of `image`; `before` maps an address to the registers there."""
    rows = db.execute(
        "SELECT sw, function_sw, form, fields, mnemonic FROM insn "
        "WHERE image=? AND aligned=1 ORDER BY sw",
        (image,),
    ).fetchall()
    code = {row[0] for row in rows}
    wanted = {
        sw
        for (sw,) in db.execute(
            "SELECT from_sw FROM edges WHERE image=? AND " + OWN_EDGES, (image,)
        )
    }
    # The decoder notes the call idiom on the edge; a table edge of an earlier run keeps it as its kind.
    calls = {
        sw
        for (sw,) in db.execute(
            "SELECT from_sw FROM edges WHERE image=? AND (note LIKE '%indirect call%' "
            "OR (kind='call' AND note LIKE 'table %'))",
            (image,),
        )
    }

    def word(address: int) -> int | None:
        state = State(0, {}, concrete=memory, assume_nw32=True)
        value = _dm_read(state, address, 4, normal_word=True)
        if not isinstance(value, Const):
            return None
        target = value.value
        return target - 0x28000000 if 0x28000000 <= target < 0x28400000 else target

    out = []
    lines: list[Line] = []
    current = None
    for sw, function, form, fields, text in rows:
        if function != current:
            lines, current = [], function
        if form in INDIRECT_FORMS and sw in wanted:
            decoded = sharcinv.merge_fields(json.loads(fields or "{}"))
            if "pmi" in decoded and "pmm" in decoded:
                out.append(
                    classify(sw, function, decoded, sw in calls, lines, word, code)
                )
        if text:
            lines.append(Line(sw, text, before.get(sw, {})))
    return out


def write(db: sqlite3.Connection, image: str, found: Iterable[Site]) -> None:
    """Publish `indirect_jumps` and the edges of returns and table targets."""
    found = list(found)
    db.execute("""CREATE TABLE IF NOT EXISTS indirect_jumps (
        image TEXT, sw INTEGER, function_sw INTEGER, kind TEXT, table_addr INTEGER,
        targets TEXT, PRIMARY KEY (image, sw)
    )""")
    db.execute("DELETE FROM indirect_jumps WHERE image=?", (image,))
    db.executemany(
        "INSERT INTO indirect_jumps VALUES (?,?,?,?,?,?)",
        (
            (image, s.sw, s.function, s.kind, s.table, ",".join(map(hex, s.targets)))
            for s in found
        ),
    )
    starts = [
        row
        for row in db.execute(
            "SELECT entry_sw, end_sw FROM functions WHERE image=? ORDER BY entry_sw",
            (image,),
        )
    ]

    def owner(sw: int) -> int | None:
        return next((a for a, b in starts if a <= sw < b), None)

    for site in found:
        if site.kind != "return" and not site.targets:
            continue
        old = db.execute(
            "SELECT delayed, cond FROM edges WHERE image=? AND from_sw=? AND "
            + OWN_EDGES,
            (image, site.sw),
        ).fetchone()
        if old is None:
            continue
        db.execute(
            "DELETE FROM edges WHERE image=? AND from_sw=? AND " + OWN_EDGES,
            (image, site.sw),
        )
        rows = [(None, "return", None, RETURN_NOTE)]
        if site.kind != "return":
            rows = [
                (t, site.kind, owner(t), "table 0x%x" % site.table)
                for t in dict.fromkeys(site.targets)
            ]
        db.executemany(
            "INSERT INTO edges VALUES (?,?,?,?,?,?,?,?,?)",
            (
                (image, site.sw, to, kind, *old, site.function, function, note)
                for to, kind, function, note in rows
            ),
        )
