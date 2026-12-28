"""Indirect jumps of tools/sharc_dev/sharc_jumps.py and the block order of sharc_flow.py, on made-up data."""

import sqlite3
from contextlib import closing

from tools.sharc_dev import sharc_flow as sf
from tools.sharc_dev import sharc_jumps as sj
from tools.sharc_dev.sharc_core.encoding import UREG_CODES
from tools.sharc_dev.sharc_core.values import Const, Unknown


def lines(*texts: str, **registers: int) -> list[sj.Line]:
    before = {UREG_CODES[n]: Const(v) for n, v in registers.items()}
    return [sj.Line(0x100 + i, text, before) for i, text in enumerate(texts)]


DISPATCH = (
    "R0 = compu(R6, R2); M4 = R6",
    "JUMP IF GE delayed  target=0x200",
    "I4 = 0x9000",
    "I12 = DM(I4, M4) u=0",
)
JUMP = {"pmi": 4, "pmm": 5}


def classify(earlier, table=(0x10, 0x11, 0x12)):
    words = {0x9000 + 4 * i: t for i, t in enumerate(table)}
    code = {0x10, 0x11, 0x12}
    return sj.classify(0x150, 0x100, JUMP, False, False, earlier, words.get, code)


def test_a_compare_bounds_the_table() -> None:
    found = classify(lines(*DISPATCH, R2=3, I4=0x9000))
    assert (found.kind, found.table, found.targets) == (
        "jump",
        0x9000,
        (0x10, 0x11, 0x12),
    )


def test_no_bound_or_a_bad_entry_stays_unknown() -> None:
    assert classify(lines(*DISPATCH, I4=0x9000)).targets == ()  # the limit is unknown
    assert classify(lines(*DISPATCH[2:], I4=0x9000)).targets == ()  # no compare
    bad = lines(*DISPATCH, R2=3, I4=0x9000)
    assert classify(bad, table=(0x10, 0x999, 0x12)).targets == ()


LOAD = "I12 = DM(I6, M7) u=0"


def returns(before, preds=None, texts=None) -> bool:
    return sj.is_return("I12", "M14", 1, before, texts or {}, preds or {})


def test_only_the_saved_return_address_makes_a_return() -> None:
    assert returns([LOAD])
    assert returns(["B12 = DM(I6, M7) u=0", "F4 = F1; I12 = B12"])
    assert not returns(["I12 = R4"])
    assert not returns(["I12 = 0x1234"])
    assert not returns(["I12 = DM(I4, M4) u=0"])
    assert not returns([])  # nothing loads it
    assert not sj.is_return("I12", "M13", 1, [LOAD], {}, {})


def test_every_way_into_the_block_must_load_it() -> None:
    preds = {1: [(2, "cond_taken"), (3, "jump")]}
    assert returns([], preds, {2: [LOAD], 3: [LOAD]})
    assert not returns([], preds, {2: [LOAD], 3: ["I12 = R4"]})
    assert not returns([], preds, {2: [LOAD]})
    assert not returns([], {1: [(2, "call_return")]}, {2: [LOAD]})
    # A load that may not run does not end the search.
    assert not returns(["IF GE " + LOAD])


def test_a_value_survives_a_join_only_when_both_paths_agree() -> None:
    assert sf.meet([{1: Const(2), 2: Const(3)}, {1: Const(2), 2: Const(4)}]) == {
        1: Const(2),
        2: Unknown("paths differ"),
    }


def test_blocks_run_after_their_forward_predecessors() -> None:
    succ = {
        1: [(3, "cond_taken"), (2, "cond_not_taken")],
        2: [(3, "fallthrough")],
        3: [(1, "loop_back")],
    }
    order, preds = sf.block_order(1, [1, 2, 3], succ)
    assert order == [1, 2, 3]
    assert 1 not in preds and sorted(p for p, _k in preds[3]) == [1, 2]


def edges_database(db) -> None:
    db.execute("CREATE TABLE functions (image, entry_sw, end_sw)")
    db.execute("INSERT INTO functions VALUES ('i', 16, 64)")
    db.execute(
        "CREATE TABLE edges (image, from_sw, to_sw, kind, delayed, cond, from_function, to_function, note)"
    )
    db.executemany(
        "INSERT INTO edges VALUES ('i',?,?,?,1,31,16,NULL,?)",
        [
            (20, None, "indirect", "PM(I4, M6) -- indirect jump"),
            (30, None, "indirect", "PM(I4, M5) -- indirect jump"),
            (40, None, "return", "after=0x2a"),
        ],
    )


def written(db, *runs) -> list:
    for found in runs:
        sj.write(db, "i", found)
    return sorted(db.execute("SELECT * FROM edges"), key=repr)


def test_a_rewritten_database_has_the_edges_of_a_fresh_one() -> None:
    first = [sj.Site(20, 16, "return"), sj.Site(30, 16, "jump", 0x9000, (32, 33))]
    # A later version of the analysis knows less about one site and more about none.
    later = [sj.Site(20, 16, "jump"), sj.Site(30, 16, "jump", 0x9000, (32,))]
    with (
        closing(sqlite3.connect(":memory:")) as old,
        closing(sqlite3.connect(":memory:")) as fresh,
    ):
        edges_database(old)
        edges_database(fresh)
        assert written(old, first, later) == written(fresh, later)
        kinds = {(r[1], r[2], r[3], r[8]) for r in written(old, later)}
    assert kinds == {
        (20, None, "indirect", "PM(I4, M6) -- indirect jump"),
        (30, 32, "jump", "table 0x9000; was PM(I4, M5) -- indirect jump"),
        (40, None, "return", "after=0x2a"),
    }
