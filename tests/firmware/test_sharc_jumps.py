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


def classify(earlier, fields=JUMP, table=(0x10, 0x11, 0x12)):
    words = {0x9000 + 4 * i: t for i, t in enumerate(table)}
    return sj.classify(
        0x150, 0x100, fields, False, earlier, words.get, {0x10, 0x11, 0x12}
    )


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


def test_return_through_the_frame_is_a_return() -> None:
    back = {"pmi": 4, "pmm": 6}
    assert classify(lines("I12 = DM(I6, M7) u=0"), back).kind == "return"
    assert classify(lines("I12 = DM(I4, M4) u=0"), back).kind == "jump"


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


def test_writing_twice_gives_the_same_edges() -> None:
    with closing(sqlite3.connect(":memory:")) as db:
        db.execute("CREATE TABLE functions (image, entry_sw, end_sw)")
        db.execute("INSERT INTO functions VALUES ('i', 16, 64)")
        db.execute(
            "CREATE TABLE edges (image, from_sw, to_sw, kind, delayed, cond, from_function, to_function, note)"
        )
        db.executemany(
            "INSERT INTO edges VALUES ('i',?,?,?,1,31,16,NULL,?)",
            [
                (20, None, "indirect", "x"),
                (30, None, "indirect", "x"),
                (40, None, "return", "after=0x2a"),
            ],
        )
        found = [sj.Site(20, 16, "return"), sj.Site(30, 16, "jump", 0x9000, (32, 32))]
        dump = []
        for _ in range(2):
            sj.write(db, "i", found)
            dump.append(
                sorted(db.execute("SELECT from_sw, to_sw, kind, note FROM edges"))
            )
        assert (
            dump[0]
            == dump[1]
            == [
                (20, None, "return", sj.RETURN_NOTE),
                (30, 32, "jump", "table 0x9000"),
                (40, None, "return", "after=0x2a"),
            ]
        )
