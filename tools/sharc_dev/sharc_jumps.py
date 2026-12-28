"""sharc_jumps.py: what each indirect jump of a SHARC image is.

`return`: the compiler's return jump, `(M14, I12)`, with I12 loaded from the saved return address `DM(I6, M7)` on
every path to it (docs/findings/53-stock-dsp-shape.md). `table`: the target comes from a table at a known address,
and a compare before it gives the number of entries. `unknown`: everything else.
Nothing is guessed: a table without a bound, or with an entry that is no instruction, stays unknown.

Writes the table `indirect_jumps` and rewrites the `edges` rows of the sites it resolves. An edge it writes ends
with `; was <the decoder's note>`; each run first puts those rows back, so a database that was written before and a
fresh one end up with the same edges.
"""

from __future__ import annotations

import bisect
import collections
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
WAS = "; was "
# The edges this module wrote (their note keeps the decoder's).
OWN_EDGES = "coalesce(note,'') LIKE '%; was PM(I%'"
SAVED_RETURN = "DM(I6, M7)"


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


def is_return(
    register: str,
    modifier: str,
    block: int,
    before: Sequence[str],
    texts: Mapping[int, Sequence[str]],
    preds: Mapping[int, Sequence[tuple[int, str]]],
) -> bool:
    """A jump through `(M14, I12)` where I12 holds the saved return address on every path.

    `before` are the instructions of the site's block ahead of it, `texts` those of each block and `preds` the
    (block, kind) pairs that lead to a block. B12 counts as I12: a write to B12 loads I12 too.
    """
    if (register, modifier) != ("I12", "M14"):
        return False
    todo: list[tuple[int, Sequence[str], str]] = [(block, before, "I12")]
    seen: set[tuple[int, str]] = set()
    loaded = False
    while todo:
        block, lines, wanted = todo.pop()
        names = "I12|B12" if wanted == "I12" else "B12"
        for text in reversed(lines):
            found = re.search(r"\b(?:%s) = (DM\([^)]*\)|[^;]+)" % names, text)
            if not found:
                continue
            value = found.group(1).split(" u=")[0].strip()
            if value == "B12" and wanted == "I12":
                wanted = names = "B12"
                continue
            if value != SAVED_RETURN:
                return False
            loaded = True
            if not text.startswith("IF "):
                break
        else:
            # No load that always runs: every way into the block must have one.
            if not preds.get(block):
                return False
            for pred, kind in preds[block]:
                if kind == "call_return":
                    return False
                if (pred, wanted) not in seen:
                    seen.add((pred, wanted))
                    todo.append((pred, texts.get(pred, ()), wanted))
    return loaded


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
    returns: bool,
    earlier: Sequence[Line],
    word: Any,
    code: Any,
) -> Site:
    """One indirect jump site. `word(address)` reads the image, `code` holds the instruction addresses and
    `returns` is what is_return says of it."""
    register = "I%d" % (8 + fields["pmi"])
    if returns:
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
            "SELECT from_sw FROM edges WHERE image=? AND (kind='indirect' OR "
            + OWN_EDGES
            + ")",
            (image,),
        )
    }
    # The decoder notes the call idiom on the edge.
    calls = {
        sw
        for (sw,) in db.execute(
            "SELECT from_sw FROM edges WHERE image=? AND note LIKE '%indirect call%'",
            (image,),
        )
    }
    ends: dict[int, int] = dict(
        db.execute("SELECT start_sw, end_sw FROM bblocks WHERE image=?", (image,))
    )
    starts = sorted(ends)

    def block_of(sw: int) -> int:
        i = bisect.bisect_right(starts, sw) - 1
        return starts[i] if i >= 0 and sw < ends[starts[i]] else sw

    texts: dict[int, list[str]] = collections.defaultdict(list)
    for sw, _function, _form, _fields, text in rows:
        if text:
            texts[block_of(sw)].append(text)
    preds: dict[int, list[tuple[int, str]]] = collections.defaultdict(list)
    for start, to, kind in db.execute(
        "SELECT from_block, to_block, kind FROM succ WHERE image=? "
        "AND to_block IS NOT NULL ORDER BY from_block, to_block, kind",
        (image,),
    ):
        preds[to].append((start, kind))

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
    in_block: list[str] = []
    block = None
    for sw, function, form, fields, text in rows:
        if function != current:
            lines, current = [], function
        if block_of(sw) != block:
            in_block, block = [], block_of(sw)
        if form in INDIRECT_FORMS and sw in wanted:
            decoded = sharcinv.merge_fields(json.loads(fields or "{}"))
            if "pmi" in decoded and "pmm" in decoded:
                returns = is_return(
                    "I%d" % (8 + decoded["pmi"]),
                    "M%d" % (8 + decoded["pmm"]),
                    block,
                    in_block,
                    texts,
                    preds,
                )
                out.append(
                    classify(
                        sw,
                        function,
                        decoded,
                        sw in calls,
                        returns,
                        lines,
                        word,
                        code,
                    )
                )
        if text:
            lines.append(Line(sw, text, before.get(sw, {})))
            in_block.append(text)
    return out


def restore(db: sqlite3.Connection, image: str) -> None:
    """Put the decoder's indirect edge back where an earlier run wrote its own."""
    rows = db.execute(
        "SELECT from_sw, delayed, cond, from_function, note FROM edges "
        "WHERE image=? AND " + OWN_EDGES,
        (image,),
    ).fetchall()
    db.execute("DELETE FROM edges WHERE image=? AND " + OWN_EDGES, (image,))
    original = {row[0]: row for row in rows}
    db.executemany(
        "INSERT INTO edges VALUES (?,?,NULL,'indirect',?,?,?,NULL,?)",
        (
            (image, sw, delayed, cond, function, note.partition(WAS)[2])
            for sw, delayed, cond, function, note in original.values()
        ),
    )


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

    restore(db, image)
    for site in found:
        if site.kind != "return" and not site.targets:
            continue
        old = db.execute(
            "SELECT delayed, cond, note FROM edges "
            "WHERE image=? AND from_sw=? AND kind='indirect'",
            (image, site.sw),
        ).fetchone()
        if old is None:
            continue
        delayed, cond, note = old
        db.execute(
            "DELETE FROM edges WHERE image=? AND from_sw=? AND kind='indirect'",
            (image, site.sw),
        )
        targets = list(dict.fromkeys(site.targets))
        rows = [(None, "return", None, "return")]
        if site.kind != "return":
            choice = ", one of %d" % len(targets) if len(targets) > 1 else ""
            rows = [
                (t, site.kind, owner(t), "table 0x%x%s" % (site.table, choice))
                for t in targets
            ]
        db.executemany(
            "INSERT INTO edges VALUES (?,?,?,?,?,?,?,?,?)",
            (
                (
                    image,
                    site.sw,
                    to,
                    kind,
                    delayed,
                    cond,
                    site.function,
                    function,
                    what + WAS + note,
                )
                for to, kind, function, what in rows
            ),
        )
