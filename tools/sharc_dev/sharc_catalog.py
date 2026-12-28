#!/usr/bin/env python3
"""sharc_catalog.py: the function catalog in out/sharcdb/<image>.sqlite.

    uv run python -m tools.sharc_dev.sharc_catalog dt2-1.17 dn2-1.12
    uv run python -m tools.sharc_dev.sharc_catalog dt2-1.17 dn2-1.12 --profile dt2-1.17=out/prof.txt
    uv run python -m tools.coldfire.fw catalog -i dt2-1.17 --cpu sharc --grade

Builds the full function index and the `catalog` and `catalog_groups` tables
for each image and writes the TSV and graph JSON files next to them. Every function of the database has a row.
Column `candidate` is 1 for the functions near an existing anchor, on the voice, master or frame call path, hot
in a profile, or called from many places; `tags` holds the reasons. Inputs: out/sharcdb/<image>.sqlite (also of the old image),
ports/<image>.toml. The ColdFire catalogue is tools/coldfire/atlas.py;
the shared part is tools/firmware/catalog.py.
"""

from __future__ import annotations

import argparse
import bisect
import collections
import os
import re
import sqlite3
import sys
import tempfile
from collections.abc import Callable, Iterator, Mapping, Sequence
from contextlib import ExitStack, closing, contextmanager
from pathlib import Path
from typing import Any, NamedTuple, cast

from tools.firmware import catalog as shared
from tools.firmware.artifacts import CatalogExports, FirmwareArtifacts, database_path
from tools.firmware.catalog import (
    STRONG_PAIR,
    catalog_grade,
    group_edges,
    louvain_groups,
    suggest_rule,
)
from tools.firmware.query_db import (
    FUNCTION_NAMES_SQL,
    ROOT,
    SHARC_DIR,
    _has,
    open_ro,
    short_image,
)
from tools.sharc_dev import (
    reader_content,
    sharc_flow,
    sharc_jumps,
    sharc_names,
    sharc_observations,
    sharc_params,
    sharc_working_names,
)
from tools.sharc_dev.fw_query import Sharc, port_anchors
from tools.sharc_dev.fw_query import anchor_sw as anchor_sw
from tools.sharc_dev.sharcdb.release import ReleaseDatabase

# The DSP image did not change 1.16 -> 1.17 or 1.11 -> 1.12 (finding 53), so compare with the release before.
DSP_OLD = {"dt2-1.17": "dt2-1.15C", "dn2-1.12": "dn2-1.10E"}
# Call-graph roots (short-word addresses) of the frame, voice and master code (docs/findings/53-stock-dsp-shape.md).
DSP_ROOTS = {
    "dt2-1.17": {"frame": 0x1C2B24, "voice": 0x1C642A, "master": 0x1C207B},
    "dn2-1.12": {"frame": 0x1C2712, "voice": 0x1C8EF1, "master": 0x1C1F1E},
}
# Call depth from each root that counts as on its path.
PATH_DEPTH = {"voice": 6, "master": 6, "frame": 3}
HOT_COUNT = 60  # the hottest functions of a profile get the tag `hot`
HELPER_MIN_CALLERS = 8
# A function paired by call shape needs a similar size: at most this far apart.
SHAPE_MIN_SLACK = 2
SHAPE_REL_SLACK = 0.25
# Function labels of sharcdb that make the role `io`.
IO_LABELS = frozenset({"driver/peripheral", "DMA/descriptor construction"})
# Hint thresholds.
MIN_TABLE_LITERALS = 2
MIN_BITFIELD_INSNS = 6
# Tags that put a function on the voice, master or frame path.
PATH_TAGS = ("voice_path", "master_path", "frame_path")
# Score weights (see dsp_score).
W_GRADE, W_PAIR, W_PATH, W_HOT, W_HELPER, W_ANCHORED = (
    4.0,
    2.0,
    1.5,
    1.0,
    0.5,
    -3.0,
)
ADDR_FMT = "0x%06x"

CATALOG_COLUMNS = (
    ("addr", "INTEGER"),
    ("name", "TEXT"),
    ("size", "INTEGER"),
    ("tags", "TEXT"),
    ("reloc_hash", "TEXT"),
    ("hash_count", "INTEGER"),
    ("stable", "INTEGER"),
    ("pair_addr", "INTEGER"),
    ("pair_method", "TEXT"),
    ("pair_same_hash", "INTEGER"),
    ("anchors", "TEXT"),
    ("rule_kind", "TEXT"),
    ("rule_ordinal", "INTEGER"),
    ("rule_both", "INTEGER"),
    ("anchor_grade", "INTEGER"),
    ("score", "REAL"),
    ("group", "INTEGER"),
    ("bytes", "INTEGER"),
    ("role", "TEXT"),
    ("label", "TEXT"),
    ("callers", "INTEGER"),
    ("callees", "INTEGER"),
    ("loops", "INTEGER"),
    ("do", "INTEGER"),
    ("recip", "INTEGER"),
    ("lit_data", "INTEGER"),
    ("abs_dm", "INTEGER"),
    ("prof_insns", "INTEGER"),
    ("hints", "TEXT"),
    ("candidate", "INTEGER"),
    ("known_name", "TEXT"),
    ("name_source", "TEXT"),
    ("name_ref", "TEXT"),
    ("name_mark", "TEXT"),
    ("name_text", "TEXT"),
    ("params", "TEXT"),
)


def dsp_score(
    grade: int,
    pair_method: str | None,
    tags: Sequence[str],
    anchors: Sequence[str],
) -> float:
    return (
        W_GRADE * grade
        + W_PAIR * (pair_method in STRONG_PAIR)
        + W_PATH * any(t in PATH_TAGS for t in tags)
        + W_HOT * ("hot" in tags)
        + W_HELPER * ("helper" in tags)
        + W_ANCHORED * bool(anchors)
    )


class DspImg:
    """Facts of one DSP image used by the catalog."""

    def __init__(self) -> None:
        self.fn: dict[
            int, tuple[int, int, str, str]
        ] = {}  # entry -> end, insns, name, label
        self.starts: list[int] = []
        self.hs: dict[int, str] = {}
        self.blen: dict[int, int] = {}
        self.groups: dict[str, list[int]] = {}
        self.callees: dict[int, list[int]] = {}
        self.callers: dict[int, set[int]] = {}
        self.callee_n: dict[int, collections.Counter[int]] = {}
        self.insn: dict[int, collections.Counter[str]] = {}
        self.loops: collections.Counter[int] = collections.Counter()
        self.do: collections.Counter[int] = collections.Counter()
        self.lit_data: collections.Counter[int] = collections.Counter()
        self.abs_dm: collections.Counter[int] = collections.Counter()
        self.anch: dict[int, list[str]] = {}

    def owner(self, sw: int) -> int | None:
        """Entry of the function that contains short word `sw`."""
        i = bisect.bisect_right(self.starts, sw) - 1
        if i >= 0 and sw < self.fn[self.starts[i]][0]:
            return self.starts[i]
        return None

    def n_callers(self, f: int) -> int:
        return len(self.callers.get(f, ()))


def count_insns(rows: Any) -> dict[int, collections.Counter[str]]:
    """Per function: counts of reciprocal, clip and bit-field instructions."""
    out: dict[int, collections.Counter[str]] = collections.defaultdict(
        collections.Counter
    )
    for fsw, mn in rows:
        m = mn or ""
        ml = m.lower()
        ct = out[fsw]
        if "recips" in ml or "rsqrts" in ml:
            ct["recip"] += 1
        if re.search(r"= (clip|min|max|abs)\(", ml):
            ct["clip"] += 1
        if "LSHIFT" in m or "FEXT" in m or "FDEP" in m or "LEFTZ" in m:
            ct["bitfield"] += 1
    return dict(out)


def anchor_functions(image: str, d: DspImg) -> dict[int, list[str]]:
    """Existing SHARC anchors of the port by containing function."""
    out: dict[int, list[str]] = {}
    for anchor in port_anchors(image):
        sw = anchor_sw(anchor)
        f = d.owner(sw) if sw is not None else None
        if f is not None:
            out.setdefault(f, []).append(anchor["name"])
    return out


def call_edges(
    rows: Sequence[tuple[int, int, int]],
    jumps: Sequence[sharc_jumps.Site],
    owner: Callable[[int], int | None],
) -> list[tuple[int, int]]:
    """(from, to) function pairs in site order: the decoder's edges (site, from, to) and the table targets."""
    found = list(rows)
    for site in jumps:
        if site.function is None:
            continue
        for target in dict.fromkeys(site.targets):
            to = owner(target)
            if to is not None and to != site.function:
                found.append((site.sw, site.function, to))
    return [(f, t) for _sw, f, t in sorted(found, key=lambda x: x[0])]


def blob_path(image: str) -> str:
    return os.path.join(ROOT, "out", "sections", image, "section_7_BLOB.bin")


def open_image(image: str, database: str | None):
    """`database` as it is, or the current analysis of `image`."""
    from tools.sharc_dev import sharc

    if database is not None:
        return sharc.Image(image, database, blob_path(image))
    return sharc.load(
        image, sections_dir=os.path.join(ROOT, "out", "sections"), db_dir=SHARC_DIR
    )


def collect_dsp(
    image: str,
    jumps: Sequence[sharc_jumps.Site] = (),
    database: str | None = None,
) -> DspImg:
    """Read the sharcdb of `image` and its port file; `jumps` adds the targets read from tables."""
    im = open_image(image, database)
    db = im.db
    d = DspImg()
    d.fn = {
        e: (end, n, name or "", label or "")
        for e, end, n, name, label in db.execute(
            "SELECT entry_sw, end_sw, n_insns, name, label FROM functions WHERE image=?",
            (image,),
        )
    }
    d.starts = sorted(d.fn)
    groups: dict[str, list[int]] = collections.defaultdict(list)
    for e, h, bl in db.execute(
        "SELECT entry_sw, reloc_hash, byte_len FROM func_hash WHERE image=?", (image,)
    ):
        d.hs[e] = h
        d.blen[e] = bl
    for e in sorted(d.hs):
        groups[d.hs[e]].append(e)
    d.groups = dict(groups)
    callees: dict[int, list[int]] = collections.defaultdict(list)
    callers: dict[int, set[int]] = collections.defaultdict(set)
    callee_n: dict[int, collections.Counter[int]] = collections.defaultdict(
        collections.Counter
    )
    decoded = db.execute(
        "SELECT from_sw, from_function, to_function FROM edges WHERE image=? AND kind IN ('call','jump') "
        "AND to_function IS NOT NULL AND from_function IS NOT NULL AND from_function!=to_function "
        "AND NOT " + sharc_jumps.OWN_EDGES + " ORDER BY from_sw",
        (image,),
    ).fetchall()
    for caller, t in call_edges(decoded, jumps, d.owner):
        if caller in d.fn and t in d.fn:
            if t not in callees[caller]:
                callees[caller].append(t)
            callers[t].add(caller)
            callee_n[caller][t] += 1
    d.callees, d.callers, d.callee_n = dict(callees), dict(callers), dict(callee_n)
    d.insn = count_insns(
        db.execute(
            "SELECT function_sw, mnemonic FROM insn WHERE image=? AND function_sw IS NOT NULL",
            (image,),
        )
    )
    for f, kind in db.execute(
        "SELECT function_sw, kind FROM loops WHERE image=?", (image,)
    ):
        d.loops[f] += 1
        if kind == "hw_do":
            d.do[f] += 1
    for sw, in_data in db.execute(
        "SELECT sw, in_data_range FROM literals WHERE image=?", (image,)
    ):
        f = d.owner(sw)
        if f is not None and in_data:
            d.lit_data[f] += 1
    for (sw,) in db.execute(
        "SELECT sw FROM mem_access WHERE image=? AND abs_address IS NOT NULL", (image,)
    ):
        f = d.owner(sw)
        if f is not None:
            d.abs_dm[f] += 1
    im.close()
    d.anch = anchor_functions(image, d)
    return d


def old_groups(image: str) -> dict[str, list[int]] | None:
    """Hash groups of the old image of `image`, None when its sharcdb is missing."""
    old = DSP_OLD.get(image)
    if not old or not os.path.exists(database_path(old, "sharc", SHARC_DIR)):
        return None
    return collect_dsp(old).groups


def bfs(d: DspImg, root: int, max_depth: int) -> dict[int, int]:
    """Call depth of every function within `max_depth` calls of `root`."""
    depth = {root: 0}
    queue = [root]
    while queue:
        nxt = []
        for f in queue:
            for t in d.callees.get(f, ()):
                if t not in depth and depth[f] < max_depth:
                    depth[t] = depth[f] + 1
                    nxt.append(t)
        queue = nxt
    return depth


def read_profile(path: str, d: DspImg) -> collections.Counter[int]:
    """Executed instructions per function. A line is: hex address, two fields, count."""
    per_addr: collections.Counter[int] = collections.Counter()
    with open(path) as fh:
        for ln in fh:
            t = ln.split()
            if len(t) >= 4:
                per_addr[int(t[0], 16)] += int(t[3])
    out: collections.Counter[int] = collections.Counter()
    for a, n in per_addr.items():
        f = d.owner(a)
        if f is not None:
            out[f] += n
    return out


def pair_up(a: DspImg, b: DspImg) -> dict[int, tuple[int, str]]:
    """Functions of `a` -> (function of `b`, method). Unique hashes first, then call shape."""
    m: dict[int, tuple[int, str]] = {}
    used: set[int] = set()
    for h, fs in a.groups.items():
        gb = b.groups.get(h, [])
        if len(fs) == 1 and len(gb) == 1:
            m[fs[0]] = (gb[0], "strict")
            used.add(gb[0])
    changed = True
    while changed:
        changed = False
        for fa, (fb, _method) in list(m.items()):
            ca, cb = a.callees.get(fa, []), b.callees.get(fb, [])
            if len(ca) != len(cb):
                continue
            for x, y in zip(ca, cb, strict=True):
                if x in m or y in used:
                    continue
                nx, ny = a.fn[x][1], b.fn[y][1]
                if abs(nx - ny) <= max(SHAPE_MIN_SLACK, SHAPE_REL_SLACK * max(nx, ny)):
                    m[x] = (y, "shape")
                    used.add(y)
                    changed = True
    return m


def dsp_role(
    label: str, in_voice: bool, in_master: bool, in_frame: bool, is_voice_root: bool
) -> str:
    if label in IO_LABELS:
        role = "io"
    elif in_voice and not in_master:
        role = "voice"
    elif in_master and not in_voice:
        role = "master/fx"
    elif in_voice and in_master:
        role = "util"
    elif in_frame:
        role = "frame"
    else:
        role = "other"
    return "voice" if is_voice_root else role


def dsp_hints(d: DspImg, f: int, label: str) -> list[str]:
    mix = d.insn.get(f, collections.Counter())
    hints = []
    if d.do[f]:
        hints.append("DO%d" % d.do[f])
    if mix["recip"]:
        hints.append("recip%d" % mix["recip"])
    if d.lit_data[f] >= MIN_TABLE_LITERALS:
        hints.append("tables%d" % d.lit_data[f])
    if mix["clip"]:
        hints.append("clip")
    if mix["bitfield"] >= MIN_BITFIELD_INSNS:
        hints.append("bitfield")
    if d.abs_dm[f]:
        hints.append("absDM%d" % d.abs_dm[f])
    if label and label != "unclassified/mixed":
        hints.append(label)
    return hints


def dsp_tags(
    d: DspImg, depth: dict[str, dict[int, int]], hot: Sequence[int]
) -> dict[int, set[str]]:
    """Tags per candidate function: a function with a tag is a candidate."""
    tags: dict[int, set[str]] = collections.defaultdict(set)
    for f in d.anch:
        tags[f].add("anchor")
        for t in d.callees.get(f, ()):
            tags[t].add("near")
        for t in d.callers.get(f, ()):
            tags[t].add("near")
    for name, reached in depth.items():
        for f in reached:
            tags[f].add(name + "_path")
    for f in hot:
        tags[f].add("hot")
    for f in d.fn:
        if d.n_callers(f) >= HELPER_MIN_CALLERS:
            tags[f].add("helper")
    return dict(tags)


def dsp_depths(image: str, d: DspImg) -> dict[str, dict[int, int]]:
    roots = DSP_ROOTS[image]
    for name, root in roots.items():
        if root not in d.fn:
            raise ValueError("%s: %s root 0x%x is not a function" % (image, name, root))
    return {name: bfs(d, root, PATH_DEPTH[name]) for name, root in roots.items()}


def function_role(
    image: str, entry: int, label: str, depth: dict[str, dict[int, int]]
) -> str:
    return dsp_role(
        label,
        entry in depth["voice"],
        entry in depth["master"],
        entry in depth["frame"],
        entry == DSP_ROOTS[image]["voice"],
    )


def dsp_groups(d: DspImg, candidates: Sequence[int]) -> dict[int, int]:
    """Group id per function. Candidates and the rest are clustered apart, so that the groups of the candidates,
    and the labels written on them, do not depend on the other functions. A candidate that is alone has group -1,
    another function that is alone has -2, so that no group holds both kinds."""
    chosen = set(candidates)
    ids: dict[int, int] = {}
    parts = (sorted(chosen), [f for f in d.starts if f not in chosen])
    for part, alone in zip(parts, (-1, -2), strict=True):
        first = max(ids.values(), default=-1) + 1
        groups = louvain_groups(part, group_edges(part, d.callee_n))
        ids.update({a: g + first if g >= 0 else alone for a, g in groups.items()})
    return ids


def observed_rows(
    image: str,
    d: DspImg,
    params: Sequence[sharc_params.Param] | None,
    report: Callable[[str], None] = print,
    database: str | None = None,
) -> list[sharc_observations.Observation]:
    """The observations of `image` from its local files; none when it has no files."""
    directory = FirmwareArtifacts(image, "sharc").observed
    if not directory.is_dir():
        return []
    with closing(Sharc(image, database)) as src:
        sha = src.meta.get("image_sha256", "")
    images = sharc_observations.accepted_images(image, sha)
    known = None
    if params is None:
        report("%s: observed parameter names are not checked: no table" % image)
    else:
        known = {"%s:%s" % (p.page, p.parameter) for p in params}
    return sharc_observations.read(directory, images, sha, set(d.fn), known, report)


def dsp_names(
    image: str,
    d: DspImg,
    more: Sequence[dict[int, sharc_names.Name]] = (),
    database: str | None = None,
) -> dict[int, sharc_names.Name]:
    """The known name of each function of `image` that has one. `more` are candidates of other sources."""
    with closing(Sharc(image, database)) as src:
        anchors, notes = src.declared_anchors(), src.note_records()
    findings = sharc_names.finding_names(image)
    # The file is written by hand, so a wrong address in it is an error.
    wrong = sorted(set(findings) - set(d.fn))
    if wrong:
        raise ValueError(
            "%s: names file addresses that are no function: %s"
            % (image, ", ".join(map(hex, wrong)))
        )
    found = sharc_names.choose(
        [
            sharc_names.port_names(anchors),
            findings,
            sharc_names.note_names(notes),
            sharc_names.carried_from(image, d.hs),
            *more,
            sharc_names.rule_names({f: v[3] for f, v in d.fn.items()}),
        ]
    )
    return {f: name for f, name in found.items() if f in d.fn}


class Analysis(NamedTuple):
    """Facts of one image that need the register walk."""

    base: int  # DSP address of the frame copy
    params: list[sharc_params.Param] | None  # None: no ColdFire side to make it from
    reads: set[tuple[int, int, int]]  # function, frame offset, site
    jumps: list[sharc_jumps.Site]

    def read_labels(self) -> dict[int, str]:
        """Per function, the parameters whose frame words it reads directly."""
        labels = sharc_params.labels(self.params or (), sharc_params.read_aliases())
        found: dict[int, set[str]] = collections.defaultdict(set)
        for function, offset, _sw in self.reads:
            found[function].update(labels.get(offset, ()))
        return {f: "; ".join(sorted(v)) for f, v in found.items() if v}


def frame_table_or_none(
    image: str, report: Callable[[str], None]
) -> tuple[sharc_params.Layout, list[sharc_params.Param], int] | None:
    """The parameter table, or one line that says why there is none."""
    try:
        return sharc_params.frame_table(image)
    except sharc_params.MissingInput as exc:
        report("%s: no parameter table: %s" % (image, exc))
        return None


def analyse(
    image: str,
    report: Callable[[str], None] = print,
    database: str | None = None,
) -> Analysis:
    """Walk the functions once: the frame words each reads, and what its indirect jumps are."""
    table = frame_table_or_none(image, report)
    im = open_image(image, database)
    memory = im._mem()
    before: dict[int, Any] = {}
    accesses: list[tuple[int, int, Any, int]] = []
    for step in sharc_flow.walk(im.db, image, memory):
        before[step.sw] = step.before
        accesses.extend(sharc_params.load_accesses([step]))
    jumps = sharc_jumps.sites(im.db, image, memory, before)
    if table is None:
        im.close()
        return Analysis(0, None, set(), jumps)
    layout, params, base = table
    # Loads at a fixed address, also from instructions outside the walk.
    accesses.extend(
        (function, sw, address, 2)
        for function, sw, address in im.db.execute(
            "SELECT i.function_sw, m.sw, m.abs_address FROM mem_access m "
            "JOIN insn i ON i.image=m.image AND i.sw=m.sw AND i.aligned=1 "
            "WHERE m.image=? AND m.direction='load' AND m.abs_address IS NOT NULL "
            "AND i.function_sw IS NOT NULL",
            (image,),
        )
    )
    im.close()
    reads = sharc_params.direct_reads(accesses, base, layout)
    return Analysis(base, params, reads, jumps)


def dsp_rows(
    image: str,
    d: DspImg,
    other: DspImg | None,
    pair: dict[int, tuple[int, str]],
    old: dict[str, list[int]] | None,
    prof: collections.Counter[int],
    names: dict[int, sharc_names.Name] | None = None,
    reads: dict[int, str] | None = None,
) -> list[dict[str, Any]]:
    """One catalog row per function of `d`; `pair` maps an address to (address on `other`, method)."""
    depth = dsp_depths(image, d)
    hot = [f for f, _n in prof.most_common(HOT_COUNT)]
    tags = dsp_tags(d, depth, hot)
    rows = []
    for f in d.starts:
        _end, size, name, label = d.fn[f]
        h = d.hs.get(f)
        group = d.groups.get(h, []) if h else []
        kind, ordinal = (
            suggest_rule(f, group, False, "sharc_func") if h else ("none", None)
        )
        stable = int(h in old) if old is not None and h else None
        pair_addr, method = pair.get(f, (None, None))
        same_hash: int | None = None
        both: int | None = None
        if other is not None and pair_addr is not None:
            oh = other.hs.get(pair_addr)
            same_hash = int(oh is not None and oh == h)
            if kind == "sharc_func" and h:
                if oh is None:
                    both = 0
                else:
                    okind, oord = suggest_rule(
                        pair_addr, other.groups.get(oh, []), False, "sharc_func"
                    )
                    both = int(okind == kind and oord == ordinal and oh == h)
        grade = catalog_grade(kind, stable, method, both)
        anchors = d.anch.get(f, [])
        reasons = sorted(tags.get(f, ()))
        role = function_role(image, f, label, depth)
        known = (names or {}).get(f)
        rows.append(
            {
                "addr": f,
                "name": name,
                "size": size,
                "tags": ",".join(reasons),
                "reloc_hash": h,
                "hash_count": len(group),
                "stable": stable,
                "pair_addr": pair_addr,
                "pair_method": method,
                "pair_same_hash": same_hash,
                "anchors": ",".join(anchors),
                "rule_kind": kind,
                "rule_ordinal": ordinal,
                "rule_both": both,
                "anchor_grade": grade,
                "score": dsp_score(grade, method, reasons, anchors),
                "group": -1,
                "bytes": d.blen.get(f),
                "role": role,
                "label": label,
                "callers": d.n_callers(f),
                "callees": len(d.callees.get(f, ())),
                "loops": d.loops[f],
                "do": d.do[f],
                "recip": d.insn.get(f, collections.Counter())["recip"],
                "lit_data": d.lit_data[f],
                "abs_dm": d.abs_dm[f],
                "prof_insns": prof[f] if prof else None,
                "hints": ";".join(dsp_hints(d, f, label)),
                "candidate": int(bool(reasons)),
                "known_name": known.name if known else None,
                "name_source": known.source if known else None,
                "name_ref": known.ref if known else None,
                "name_mark": known.mark if known else None,
                "name_text": known.text if known else None,
                "params": (reads or {}).get(f),
            }
        )
    ids = dsp_groups(d, [cast(int, r["addr"]) for r in rows if r["candidate"]])
    for r in rows:
        r["group"] = ids[cast(int, r["addr"])]
    return rows


def write_dsp_catalog(
    image: str,
    rows: list[dict[str, Any]],
    d: DspImg,
    exports: CatalogExports,
    db: sqlite3.Connection,
) -> int:
    """Write tables, TSV and graph JSON of `image`; return the group count."""
    shared.write_catalog(
        db,
        str(exports.catalog),
        rows,
        CATALOG_COLUMNS,
        ADDR_FMT,
    )
    return shared.write_catalog_groups(
        image,
        rows,
        group_edges([r["addr"] for r in rows], d.callee_n),
        db,
        str(exports.groups),
        str(exports.graph),
        ADDR_FMT,
        class_col="role",
        hint_col="label",
    )


def write_function_index(
    image: str,
    other: str | None,
    d: DspImg,
    pair: dict[int, tuple[int, str]],
    db: sqlite3.Connection,
    names: dict[int, sharc_names.Name] | None = None,
    database: str | None = None,
) -> None:
    """Publish the full inventory and annotations in the SHARC database."""
    depth = dsp_depths(image, d)
    names = dsp_names(image, d, database=database) if names is None else names
    with closing(Sharc(image, database)) as src:
        anchors_by_entry = src.declared_anchors()
        notes = src.note_records()
        db.execute(FUNCTION_NAMES_SQL)
        db.execute("DELETE FROM function_names WHERE image=?", (image,))
        db.executemany(
            "INSERT INTO function_names VALUES (?,?,?,?)",
            (
                (image, entry, sharc_names.symbol_name(entry, n), n.source)
                for entry, n in sorted(names.items())
            ),
        )
        db.execute("DROP TABLE IF EXISTS function_notes")
        db.execute("""CREATE TABLE function_notes (
            image TEXT, function_sw INTEGER, role TEXT, summary TEXT, reads TEXT,
            writes TEXT, confidence TEXT, evidence TEXT, author TEXT, created TEXT,
            PRIMARY KEY (image, function_sw)
        )""")
        db.executemany(
            "INSERT INTO function_notes VALUES (?,?,?,?,?,?,?,?,?,?)",
            ((image, *row) for row in notes.values()),
        )
        db.execute("DROP TABLE IF EXISTS function_index_meta")
        db.execute(
            "CREATE TABLE function_index_meta (key TEXT PRIMARY KEY, value TEXT)"
        )
        db.executemany(
            "INSERT INTO function_index_meta VALUES (?,?)",
            [
                ("pair_image", other or ""),
                *(
                    (k, src.meta.get(k))
                    for k in (
                        "image_sha256",
                        "build_input_sha256",
                        "min_depth",
                        "blocks",
                    )
                ),
            ],
        )
        db.execute("DROP TABLE IF EXISTS function_index")
        db.execute("""CREATE TABLE function_index (
            addr INTEGER PRIMARY KEY, end_sw INTEGER, name TEXT, decoder_label TEXT,
            anchors TEXT, note_role TEXT, note_summary TEXT, note_confidence TEXT,
            inferred_role TEXT, pair_image TEXT, pair_addr INTEGER, pair_method TEXT
        )""")
        rows = []
        for row in src.function_index(anchors_by_entry):
            entry, _end, _name, label, *_notes = row
            pair_addr, method = pair.get(entry, (None, None))
            rows.append(
                (
                    *row,
                    function_role(image, entry, label, depth),
                    other if pair_addr is not None else None,
                    pair_addr,
                    method,
                )
            )
        db.executemany(
            "INSERT INTO function_index VALUES (?,?,?,?,?,?,?,?,?,?,?,?)", rows
        )
        db.execute("DROP TABLE IF EXISTS function_anchors")
        db.execute("""CREATE TABLE function_anchors (
            function_sw INTEGER, site_sw INTEGER, name TEXT, mark TEXT, description TEXT,
            PRIMARY KEY (function_sw, name, site_sw)
        )""")
        db.executemany(
            "INSERT INTO function_anchors VALUES (?,?,?,?,?)",
            (
                (entry, site, name, mark, doc)
                for entry, anchors in anchors_by_entry.items()
                for name, site, mark, doc in anchors
            ),
        )


def catalog(
    image: str,
    other_image: str | None = None,
    out_dir: str | None = None,
    profiles: dict[str, str] | None = None,
    *,
    report: Callable[[str], None] = print,
) -> int:
    names = [short_image(name) for name in (image, other_image) if name is not None]
    if len(set(names)) != len(names):
        report("SHARC catalog pairing requires different images")
        return 2
    for n in names:
        if n not in DSP_ROOTS:
            report("no DSP roots for %s: add it to DSP_ROOTS" % n)
            return 2
        if not os.path.isfile(blob_path(n)) and not os.path.exists(
            database_path(n, "sharc", SHARC_DIR)
        ):
            report("no sharcdb and no SHARC blob for %s: %s" % (n, blob_path(n)))
            return 2
    if other_image is None:
        peer = paired_image(database_path(names[0], "sharc", SHARC_DIR))
        if peer:
            report("%s is paired with %s: name it too" % (names[0], peer))
            return 2
    # Databases and export files are replaced only after those of every image are complete.
    with ExitStack() as swaps:
        databases, exports = {}, {}
        for n in names:
            # Without the blob nothing can be built, so the database that exists is completed.
            target = (
                str(FirmwareArtifacts(n, "sharc").database)
                if os.path.isfile(blob_path(n))
                else database_path(n, "sharc", SHARC_DIR)
            )
            os.makedirs(os.path.dirname(target), exist_ok=True)
            exports[n] = swaps.enter_context(
                staged_exports(FirmwareArtifacts(n, "sharc").catalog_exports(out_dir))
            )
            databases[n] = swaps.enter_context(
                ReleaseDatabase(target).replacement(blob_path(n), name=n)
            )
        _catalog(databases, exports, profiles, report)
    return 0


@contextmanager
def staged_exports(final: CatalogExports) -> Iterator[CatalogExports]:
    """Paths to write the export files to; they move over `final` when the block ends without an error."""
    final.catalog.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=final.catalog.parent) as staging:
        staged = CatalogExports(*(Path(staging) / path.name for path in final))
        yield staged
        for source, target in zip(staged, final, strict=True):
            os.replace(source, target)


def paired_image(database: str) -> str:
    """The peer in the catalog of `database`, or ""."""
    if not os.path.exists(database):
        return ""
    with closing(open_ro(database)) as db:
        if not _has(db, "function_index_meta"):
            return ""
        row = db.execute(
            "SELECT value FROM function_index_meta WHERE key='pair_image'"
        ).fetchone()
    return row[0] if row else ""


def _catalog(
    databases: dict[str, str],
    exports: dict[str, CatalogExports],
    profiles: dict[str, str] | None,
    report: Callable[[str], None],
) -> None:
    """Write the catalog of each image into its database."""
    names = list(databases)
    analyses = {name: analyse(name, report, databases[name]) for name in names}
    images = {
        name: collect_dsp(name, analyses[name].jumps, databases[name]) for name in names
    }
    observed = {
        name: observed_rows(
            name, images[name], analyses[name].params, report, databases[name]
        )
        for name in names
    }
    seen = {name: sharc_working_names.working_names(observed[name]) for name in names}
    for n, d in images.items():
        peer = next((name for name in names if name != n), None)
        o = images[peer] if peer else None
        pair = pair_up(d, o) if o is not None else {}
        path = (profiles or {}).get(n)
        prof = read_profile(path, d) if path else collections.Counter()
        a = analyses[n]
        paired = sharc_names.observed_on_peer(
            pair, seen.get(peer or "", {}), peer or ""
        )
        known = dsp_names(n, d, [seen[n], paired], databases[n])
        rows = dsp_rows(n, d, o, pair, old_groups(n), prof, known, a.read_labels())
        working = {**paired, **seen[n]}
        n_groups = publish(
            n,
            peer,
            d,
            pair,
            rows,
            known,
            a,
            exports[n],
            observed[n],
            working,
            database=databases[n],
        )
        counts: dict[str, int] = {}
        for r in rows:
            for t in filter(None, r["tags"].split(",")):
                counts[t] = counts.get(t, 0) + 1
        report(
            "%s: rows=%d candidates=%d anchor_grade=%d groups=%d tags: %s"
            % (
                n,
                len(rows),
                sum(r["candidate"] for r in rows),
                sum(r["anchor_grade"] for r in rows),
                n_groups,
                " ".join("%s=%d" % kv for kv in sorted(counts.items())),
            )
        )
        report(summary(n, rows, a))


def publish(
    image: str,
    peer: str | None,
    d: DspImg,
    pair: dict[int, tuple[int, str]],
    rows: list[dict[str, Any]],
    names: dict[int, sharc_names.Name],
    analysis: Analysis,
    exports: CatalogExports,
    observed: Sequence[sharc_observations.Observation] = (),
    working: Mapping[int, sharc_names.Name] | None = None,
    *,
    database: str | None = None,
) -> int:
    """Everything of one image in one transaction, and its export files. Returns the group count."""
    path = database or database_path(image, "sharc", SHARC_DIR)
    with closing(sqlite3.connect(path)) as db, db:
        db.execute("BEGIN IMMEDIATE")
        sharc_jumps.write(db, image, analysis.jumps)
        groups = write_dsp_catalog(image, rows, d, exports, db)
        write_function_index(image, peer, d, pair, db, names, path)
        sharc_params.write(db, image, analysis.params, analysis.base, analysis.reads)
        sharc_observations.write(db, observed)
        sharc_working_names.write(db, image, working or {})
        sharc_names.write_origins(db, image, names)
        reader_content.publish(db)
    return groups


def summary(image: str, rows: list[dict[str, Any]], a: Analysis) -> str:
    """Counts of names by source, of parameter readers and of indirect jumps."""
    sources = collections.Counter(r["name_source"] for r in rows)
    kinds = collections.Counter(
        ("table " + s.kind) if s.targets else s.kind for s in a.jumps
    )
    return (
        "%s: names %s | parameter words=%d readers=%d read words=%d | indirect %s"
        % (
            image,
            " ".join("%s=%d" % (s, sources[s]) for s in sharc_names.SOURCES),
            len({p.offset for p in a.params or ()}),
            sum(bool(r["params"]) for r in rows),
            len({o for _f, o, _s in a.reads} & {p.offset for p in a.params or ()}),
            " ".join("%s=%d" % kv for kv in sorted(kinds.items())),
        )
    )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("image")
    ap.add_argument("other", nargs="?", help="optional peer SHARC image")
    ap.add_argument(
        "--out-dir", help="export with image-prefixed names in this directory"
    )
    ap.add_argument(
        "--profile",
        action="append",
        default=[],
        metavar="IMAGE=PATH",
        help="instruction profile of IMAGE (adds the tag hot and column prof_insns); repeatable",
    )
    args = ap.parse_args(argv)
    profiles: dict[str, str] = {}
    for spec in args.profile:
        name, sep, path = spec.partition("=")
        if not sep:
            ap.error("--profile needs IMAGE=PATH, got %r" % spec)
        profiles[short_image(name)] = path
    return catalog(args.image, args.other, args.out_dir, profiles)


if __name__ == "__main__":
    sys.exit(main())
