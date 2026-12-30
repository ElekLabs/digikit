"""sharc_params.py: which word of the ColdFire-to-DSP frame is which parameter, and who reads it.

    uv run python -m tools.sharc_dev.sharc_params dt2-1.17

The layout comes from the ColdFire frame builder: the block interrupt handler that holds the declared anchor
`cf.link.site.block_isr.frame_call` copies ranges of the smoothed parameter mirror into the frame, one group per
track and one for the FX row (docs/findings/04-coldfire-dsp-link.md). The parameter of a mirror word comes from the
ColdFire parameter descriptor table (`params`), and the DSP address of the frame copy from the declaration
`dsp.voice.value.frame_base`. Offsets are bytes of the frame; a track word is at `offset + stride * track`.

A function reads a word directly when a load has exactly its address: a constant, or a constant plus a multiple of
the track stride (tools/sharc_dev/sharc_flow.py). Data that passes through memory is not followed.
"""

from __future__ import annotations

import argparse
import os
import re
import sqlite3
import sys
from collections.abc import Iterable, Mapping, Sequence
from contextlib import closing
from pathlib import Path
from typing import Any, NamedTuple

from tools.firmware.artifacts import database_path
from tools.firmware.query_db import ATLAS_DIR, CF_DIR, ROOT, FwError, _has, open_ro
from tools.patchkit.port_files import load_port
from tools.sharc_dev.sharc_core.values import Affine, Const

FRAME_CALL = "cf.link.site.block_isr.frame_call"
FRAME_BASE = "dsp.voice.value.frame_base"
# A mirror row starts with a header; its first parameter word follows (finding 04).
ROW_HEADER = 0x22
# Descriptor owners whose mirror words are in the FX row, not in a track row.
MASTER_OWNERS = frozenset({"Chorus", "Delay", "Reverb", "Master", "Ext-in"})
# Owners of MIDI tracks: the DSP renders no audio from them.
MIDI_OWNERS = frozenset({"CC", "Src"})
WIDTHS = {"byte": 1, "short-word": 2, "normal-word": 4, "word": 4, "long-word": 8}
ALIASES = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "names", "aliases.toml"
)


class MissingInput(FwError):
    """The ColdFire side of the release is not built here."""


class Copy(NamedTuple):
    scope: str  # track, master
    offset: int  # frame byte offset (of track 0)
    length: int
    mirror: int  # mirror index of the first word


class Layout(NamedTuple):
    length: int  # payload bytes of the frame
    stride: int
    tracks: int
    copies: tuple[Copy, ...]


class Param(NamedTuple):
    offset: int
    stride: int  # 0 for a word of the FX row
    tracks: int
    scope: str
    mirror_index: int
    parameter: str
    short_name: str
    page: str
    source: str
    mark: str


def _number(text: str) -> int:
    if text.startswith(("DAT_", "FUN_")):
        return int(text[4:], 16)
    return int(text, 16) & 0xFFFFFFFF


def frame_layout(listing: str) -> Layout:
    """The frame copies of the block handler, from its listing."""
    lines = []
    for line in listing.splitlines():
        found = re.match(r"^([0-9a-f]{8})  [0-9a-f ]+?\s{2,}(.+?)\s*$", line)
        if found:
            lines.append((int(found.group(1), 16), found.group(2)))
    call = next(
        (
            i
            for i, (_a, t) in enumerate(lines)
            if t.startswith("jsr ") and _is_send(lines, i)
        ),
        None,
    )
    if call is None:
        raise FwError("frame builder: no send call with a frame address and length")
    length = _number(re.match(r"pea \((\w+)\)\.w", lines[call - 1][1]).group(1))
    base = _number(re.match(r"pea \((-?\w+)\)\.l", lines[call - 2][1]).group(1))
    strides = {
        m.group(2): int(m.group(1), 16)
        for _a, t in lines
        if (m := re.match(r"lea \((0x[0-9a-f]+),(A\d)\),\2$", t))
    }
    moves = {
        m.group(2): m.group(1)
        for _a, t in lines
        if (m := re.match(r"movea\.l (A\d),(A\d)$", t))
    }
    pushes: list[str] = []
    track: list[tuple[int, str, int, str, int]] = []  # len, src reg, src, dst reg, dst
    master: list[tuple[int, str, int, int]] = []  # len, src reg, src, dst
    for _addr, text in lines:
        if text.startswith("pea "):
            pushes.append(text[4:])
            continue
        if not text.startswith(("jsr ", "bsr ")):
            continue
        args, pushes = pushes[-3:], []
        if len(args) != 3:
            continue
        size = re.match(r"\((0x[0-9a-f]+)\)\.w$", args[0])
        source = re.match(r"\((0x[0-9a-f]+),(A\d)\)$", args[1])
        if not size or not source or source.group(2) == "A6":
            continue
        row = (int(size.group(1), 16), source.group(2), int(source.group(1), 16))
        relative = re.match(r"\((0x[0-9a-f]+),(A\d)\)$", args[2])
        absolute = re.match(r"\((-?\w+)\)\.l$", args[2])
        if relative and source.group(2) in strides and relative.group(2) in strides:
            track.append((*row, relative.group(2), int(relative.group(1), 16)))
        elif absolute:
            target = _number(absolute.group(1)) - base
            if 0 <= target < length:
                master.append((*row, target))
    if not track or not master:
        raise FwError("frame builder: the per-track or the FX copies were not found")
    source_reg, target_reg = track[0][1], track[0][3]
    row_stride, stride = strides[source_reg], strides[target_reg]
    master = [m for m in master if moves.get(source_reg) == m[1]]
    # The FX row follows the track rows; its copies may run past one row length.
    tracks = min((src for _n, _r, src, _d in master), default=0) // row_stride
    if not tracks:
        raise FwError(
            "frame builder: the FX copies do not read the row after the tracks"
        )
    copies = [
        Copy("track", dst, size, (src - ROW_HEADER) // 2)
        for size, _s, src, _d, dst in track
    ] + [
        Copy("master", dst, size, (src - tracks * row_stride - ROW_HEADER) // 2)
        for size, _r, src, dst in master
    ]
    return Layout(length, stride, tracks, tuple(sorted(copies, key=lambda c: c.offset)))


def _is_send(lines: Sequence[tuple[int, str]], i: int) -> bool:
    return (
        i >= 2
        and re.match(r"pea \(0x[0-9a-f]+\)\.w", lines[i - 1][1]) is not None
        and re.match(r"pea \(DAT_8[0-9a-f]{7}\)\.l", lines[i - 2][1]) is not None
    )


def frame_params(layout: Layout, descriptors: Iterable[Sequence[Any]]) -> list[Param]:
    """One row per frame word and parameter; `descriptors` are (mirror, long, short, owner, confidence)."""
    by_scope: dict[str, dict[int, set[tuple[str, str, str, str]]]] = {
        "track": {},
        "master": {},
    }
    for mirror, long_name, short_name, owner, confidence in descriptors:
        if not owner or owner in MIDI_OWNERS or mirror < 0:
            continue
        scope = "master" if owner in MASTER_OWNERS else "track"
        by_scope[scope].setdefault(mirror, set()).add(
            (owner, long_name or "", short_name or "", confidence or "")
        )
    out = []
    for copy in layout.copies:
        per_track = copy.scope == "track"
        for k in range(copy.length // 2):
            mirror = copy.mirror + k
            for owner, long_name, short_name, confidence in sorted(
                by_scope[copy.scope].get(mirror, ())
            ):
                out.append(
                    Param(
                        copy.offset + 2 * k,
                        layout.stride if per_track else 0,
                        layout.tracks if per_track else 1,
                        copy.scope,
                        mirror,
                        long_name,
                        short_name,
                        owner,
                        "ColdFire frame copy; descriptor table (%s)" % confidence,
                        "D",
                    )
                )
    return out


def exact_offset(address: Any, base: int, layout: Layout) -> int | None:
    """Frame offset of a load address, in the terms of track 0; None when the address is not exact."""
    if isinstance(address, int):
        value, terms = address, ()
    elif isinstance(address, Mapping) and "affine" in address:
        value = address["affine"]["constant"]
        terms = address["affine"]["terms"]
    elif isinstance(address, Const):
        value, terms = address.value, ()
    elif isinstance(address, Affine):
        value, terms = address.constant, address.terms
    else:
        return None
    if 0x28000000 <= value < 0x28400000:
        value -= 0x28000000
    offset = value - base
    if not 0 <= offset < layout.length:
        return None
    if any(coefficient % layout.stride for _name, coefficient in terms):
        return None
    block = [c for c in layout.copies if c.scope == "track"]
    start = min(c.offset for c in block)
    if start <= offset < start + layout.stride * layout.tracks:
        return start + (offset - start) % layout.stride
    return None if terms else offset


def _plus(address: Any, extra: int) -> Any:
    """An event address `extra` bytes on; None for a value that is not exact."""
    if isinstance(address, int):
        return address + extra
    if isinstance(address, Mapping) and "affine" in address:
        affine = address["affine"]
        return {"affine": {**affine, "constant": affine["constant"] + extra}}
    return None


def direct_reads(
    accesses: Iterable[tuple[int, int, Any, int]], base: int, layout: Layout
) -> set[tuple[int, int, int]]:
    """(function, frame offset of the word, site) for (function, site, address, bytes) of each load."""
    out = set()
    for function, sw, address, width in accesses:
        for extra in range(0, max(width, 2), 2):
            offset = exact_offset(_plus(address, extra), base, layout)
            if offset is not None:
                out.add((function, offset & ~1, sw))
    return out


def load_accesses(steps: Iterable[Any]) -> Iterable[tuple[int, int, Any, int]]:
    """(function, site, address, bytes) of each load of a flow walk."""
    for step in steps:
        for event in step.events:
            if event["action"] in ("load", "load-pey"):
                width = WIDTHS.get(event.get("access_width", ""), 2)
                yield step.function, step.sw, event.get("address"), width


def labels(
    params: Iterable[Param], aliases: Mapping[tuple[str, str], str]
) -> dict[int, list[str]]:
    """Frame offset -> the names a reader of the word is found by."""
    out: dict[int, list[str]] = {}
    for p in params:
        alias = aliases.get((p.page, p.parameter))
        text = "%s %s (%s)" % (p.page, p.parameter, p.short_name)
        out.setdefault(p.offset, []).append(text + (" " + alias if alias else ""))
    return out


def read_aliases(path: str = ALIASES) -> dict[tuple[str, str], str]:
    import tomllib

    with open(path, "rb") as f:
        return {
            (a["page"], a["parameter"]): a["alias"]
            for a in tomllib.load(f).get("alias", [])
        }


def _coldfire_query(image: str, table: str, sql: str) -> list[tuple[Any, ...]]:
    """Rows from the ColdFire database of `image`, or from its parameter atlas."""
    paths = [
        database_path(image, "cf", CF_DIR),
        os.path.join(ATLAS_DIR, image + ".sqlite"),
    ]
    for path in paths:
        if os.path.exists(path):
            with closing(open_ro(path)) as db:
                if _has(db, table):
                    return db.execute(sql).fetchall()
    raise MissingInput(
        "%s: no ColdFire table %s in %s" % (image, table, " or ".join(paths))
    )


def handler_listing(image: str, call: int) -> str:
    """The listing of the function that holds `call`: from the database, or from the dump it was built from."""
    path = database_path(image, "cf", CF_DIR)
    if not os.path.exists(path) or not os.path.getsize(path):
        raise MissingInput("%s: no ColdFire database %s" % (image, path))
    with closing(open_ro(path)) as db:
        row = db.execute(
            'SELECT disasm_path FROM functions WHERE entry<=? AND "end">? '
            "ORDER BY entry DESC LIMIT 1",
            (call, call),
        ).fetchone()
        if row is None:
            raise FwError("%s: no ColdFire function at 0x%x" % (image, call))
        if _has(db, "function_text"):
            body = db.execute(
                "SELECT body FROM function_text WHERE path=?", (row[0],)
            ).fetchone()
            if body:
                return body[0]
    dump = Path(ROOT) / "out" / "ghidra" / (image + "-emac") / row[0]
    if not dump.is_file():
        raise MissingInput("%s: no ColdFire listing %s" % (image, dump))
    return dump.read_text()


def declared(image: str, name: str) -> int:
    for anchor in load_port(image, Path(ROOT)).get("anchor", []):
        if anchor["name"] == name:
            return int(anchor["addr"])
    raise FwError("%s: no declaration %s in ports/" % (image, name))


def frame_table(image: str) -> tuple[Layout, list[Param], int]:
    """(layout, parameter rows, DSP address of the frame copy) of `image`."""
    layout = frame_layout(handler_listing(image, declared(image, FRAME_CALL)))
    descriptors = _coldfire_query(
        image,
        "params",
        "SELECT mirror_index, long_name, short_name, owner_name, confidence FROM params",
    )
    return layout, frame_params(layout, descriptors), declared(image, FRAME_BASE)


def write(
    db: sqlite3.Connection,
    image: str,
    params: Sequence[Param] | None,
    base: int,
    reads: Iterable[tuple[int, int, int]],
) -> None:
    """Publish `frame_params` and `param_reads`; with no `params` (no ColdFire side) neither table exists."""
    db.execute("DROP TABLE IF EXISTS frame_params")
    db.execute("DROP TABLE IF EXISTS param_reads")
    if params is None:
        return
    db.execute("""CREATE TABLE frame_params (
        image TEXT, "offset" INTEGER, stride INTEGER, tracks INTEGER, scope TEXT,
        mirror_index INTEGER, parameter TEXT, short_name TEXT, page TEXT, source TEXT,
        mark TEXT, dsp_addr INTEGER
    )""")
    db.executemany(
        "INSERT INTO frame_params VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
        ((image, *p, base + p.offset) for p in params),
    )
    db.execute(
        'CREATE TABLE param_reads (image TEXT, function_sw INTEGER, "offset" INTEGER, sw INTEGER)'
    )
    db.executemany(
        "INSERT INTO param_reads VALUES (?,?,?,?)",
        ((image, *row) for row in sorted(reads)),
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("image")
    args = ap.parse_args(argv)
    layout, params, base = frame_table(args.image)
    print("offset\tstride\tdsp_addr\tmirror\tpage\tparameter\tshort")
    for p in params:
        print(
            "0x%x\t0x%x\t0x%x\t%d\t%s\t%s\t%s"
            % (
                p.offset,
                p.stride,
                base + p.offset,
                p.mirror_index,
                p.page,
                p.parameter,
                p.short_name,
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
