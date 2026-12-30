"""sharc_flow.py: register values on the first pass through each function of a SHARC image.

Each block runs once, in an order that puts every forward predecessor before its successor. Instructions execute
in `sharc_core` (the one instruction model); this file only chooses the state a block starts with: a register keeps
a value when all forward predecessors agree on it, else it is unknown. Back edges are ignored, so a pointer that a
loop advances has the value of the first pass. Arguments are symbols (`a_R12`), so that `base + index * stride`
stays visible. Memory contents are not followed: a loaded value is unknown.
"""

from __future__ import annotations

import collections
import json
import sqlite3
from collections.abc import Iterator, Mapping
from typing import Any, NamedTuple

from tools.sharc_dev import sharcinv
from tools.sharc_dev.sharc_core import forms, sequencer
from tools.sharc_dev.sharc_core.encoding import UREG_CODES
from tools.sharc_dev.sharc_core.state import State
from tools.sharc_dev.sharc_core.values import Const, Unknown, symbol
from tools.sharc_dev.sharcdb.regdefs import register_effects

# The compiler's constant registers (docs/findings/53-stock-dsp-shape.md, "Calling convention").
CONSTANTS = {"M5": 0, "M6": 1, "M7": 0xFFFFFFFF, "M13": 0, "M14": 1, "M15": 0xFFFFFFFF}
# Registers a call keeps (same finding), with the frame and stack pointers.
KEPT_OVER_CALL = frozenset(
    ("R3", "R5", "R6", "R7", "R9", "R10", "R11", "R13", "R14", "R15")
    + ("I0", "I1", "I2", "I3", "I5", "I6", "I7", "M1", "M2", "M3", "B3")
) | frozenset(CONSTANTS)
REGISTERS = tuple("%s%d" % (kind, i) for kind in "RIM" for i in range(16))

Regs = Mapping[int, Any]


class Step(NamedTuple):
    function: int
    sw: int
    before: Regs  # ureg code -> value
    events: list[dict[str, Any]]  # the data accesses of this instruction


def entry_regs(symbolic: bool) -> dict[int, Any]:
    """State at a function entry; a block no forward edge reaches gets no argument symbols."""
    regs: dict[int, Any] = {}
    for name in REGISTERS:
        regs[UREG_CODES[name]] = (
            symbol("a_" + name) if symbolic else Unknown("not followed")
        )
    for i in range(16):
        regs[UREG_CODES["L%d" % i]] = Const(0)
    for name, value in CONSTANTS.items():
        regs[UREG_CODES[name]] = Const(value)
    return regs


def meet(states: list[Regs]) -> dict[int, Any]:
    """Keep a value only when every state has it."""
    out: dict[int, Any] = {}
    for code in sorted(set().union(*states)):
        values = [s.get(code) for s in states]
        first = values[0]
        out[code] = (
            first
            if all(v is not None and v == first for v in values)
            else Unknown("paths differ")
        )
    return out


def block_order(
    entry: int, blocks: list[int], succ: Mapping[int, list[tuple[int, str]]]
) -> tuple[list[int], dict[int, list[tuple[int, str]]]]:
    """Reverse postorder from `entry`, then from each block not reached; and the forward predecessors."""
    own = set(blocks)
    seen: set[int] = set()
    active: set[int] = set()
    order: list[int] = []
    preds: dict[int, list[tuple[int, str]]] = collections.defaultdict(list)
    for root in [entry, *sorted(blocks)]:
        if root in seen or root not in own:
            continue
        post: list[int] = []
        seen.add(root)
        active.add(root)
        stack = [(root, iter(sorted(succ.get(root, ()))))]
        while stack:
            block, edges = stack[-1]
            edge = next(edges, None)
            if edge is None:
                stack.pop()
                active.discard(block)
                post.append(block)
                continue
            to, kind = edge
            if to not in own or kind == "loop_back" or to in active:
                continue
            preds[to].append((block, kind))
            if to not in seen:
                seen.add(to)
                active.add(to)
                stack.append((to, iter(sorted(succ.get(to, ())))))
        order.extend(reversed(post))
    return order, preds


def execute(memory: Any, sw: int, form: str, fields: Any, regs: dict[int, Any]):
    """One instruction: (registers after, data access events)."""
    state = State(sw, dict(regs), assume_nw32=True)
    state.record_events = True
    try:
        out = forms._execute(state, sequencer.decode_at(memory, None, sw))
    except Exception:  # an instruction the model cannot run here
        out = []
    if not out:
        defs, _uses, _ = register_effects(form, fields)
        after = dict(regs)
        for item in defs:
            name = item[0]
            if name[:1] in "FS" and name[1:].isdigit():
                name = "R" + name[1:]
            if name in UREG_CODES:
                after[UREG_CODES[name]] = Unknown("not modelled")
        return after, []
    after = meet([o.uregs for o in out]) if len(out) > 1 else dict(out[0].uregs)
    events = [
        e
        for o in out
        for e in o.trace
        if e.get("action") in ("load", "store", "load-pey", "store-pey")
    ]
    return after, events


def walk(db: sqlite3.Connection, image: str, memory: Any) -> Iterator[Step]:
    """Every instruction of every function, once, in address order of the functions."""
    insns = {
        sw: (form, sharcinv.merge_fields(json.loads(fields or "{}")))
        for sw, form, fields in db.execute(
            "SELECT sw, form, fields FROM insn WHERE image=? AND aligned=1", (image,)
        )
        if form
    }
    ends: dict[int, int] = {}
    blocks: dict[int, list[int]] = collections.defaultdict(list)
    for start, end, function in db.execute(
        "SELECT start_sw, end_sw, function_sw FROM bblocks WHERE image=? "
        "AND function_sw IS NOT NULL ORDER BY start_sw",
        (image,),
    ):
        ends[start] = end
        blocks[function].append(start)
    succ: dict[int, list[tuple[int, str]]] = collections.defaultdict(list)
    for start, to, kind in db.execute(
        "SELECT from_block, to_block, kind FROM succ WHERE image=? "
        "AND to_block IS NOT NULL",
        (image,),
    ):
        succ[start].append((to, kind))
    order = sorted(insns)
    members: dict[int, list[int]] = collections.defaultdict(list)
    starts = sorted(ends)
    index = 0
    for sw in order:
        while index + 1 < len(starts) and starts[index + 1] <= sw:
            index += 1
        if starts and starts[index] <= sw < ends[starts[index]]:
            members[starts[index]].append(sw)

    for function in sorted(blocks):
        sequence, preds = block_order(function, blocks[function], succ)
        outs: dict[int, dict[int, Any]] = {}
        for block in sequence:
            incoming: list[Regs] = []
            for pred, kind in preds.get(block, ()):
                regs = outs.get(pred)
                if regs is None:
                    continue
                if kind == "call_return":
                    regs = dict(regs)
                    for name in REGISTERS:
                        if name not in KEPT_OVER_CALL:
                            regs[UREG_CODES[name]] = Unknown("call")
                incoming.append(regs)
            regs = meet(incoming) if incoming else entry_regs(block == function)
            for sw in members[block]:
                after, events = execute(memory, sw, *insns[sw], regs)
                yield Step(function, sw, regs, events)
                regs = after
            outs[block] = regs
