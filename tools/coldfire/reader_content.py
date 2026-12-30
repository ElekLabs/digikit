"""The reader views (tools/firmware/reader_views.py) of a ColdFire database, from its own tables.

The database builder, the atlas and the catalog each call `publish` after they write, so the views show
what is there at that moment.
"""

from __future__ import annotations

import bisect
import sqlite3
from pathlib import Path
from typing import Any

from tools.coldfire import cfdb
from tools.firmware import reader_views
from tools.firmware.query_db import (
    ROOT,
    _has,
    load_reference,
    release_of,
    short_image,
)
from tools.patchkit.port_files import has_port, load_port
from tools.sharc_dev import sharc_params


def publish(db: sqlite3.Connection) -> None:
    """Write the views inside the caller's transaction."""
    reader_views.publish(db, collect)


def collect(db: sqlite3.Connection) -> reader_views.Content:
    (image,) = db.execute("SELECT image FROM meta LIMIT 1").fetchone()
    meta = dict(db.execute("SELECT key, value FROM meta WHERE image=?", (image,)))
    release = release_of(image)
    peer = short_image(image) != release
    content = reader_views.Content(
        {
            "cpu": "coldfire",
            "core": "dsp" if peer else "main",
            "release": release,
            "image_sha256": meta.get("image_sha256", ""),
            "build_date": meta.get("build_time", ""),
        }
    )
    anchors = [] if peer else _anchors(release)
    _functions(db, image, content, anchors)
    _edges(db, image, content)
    _strings(db, image, content)
    _parameters(db, content)
    content.missing["x_reads"] = "no ColdFire analysis records who reads a parameter"
    content.missing["x_function.cost"] = "no static estimate for ColdFire code"
    content.missing["x_edge.unresolved"] = (
        "a call through a register that Ghidra did not resolve has no row"
    )
    return content


def _anchors(release: str) -> list[dict[str, Any]]:
    """Declared ColdFire anchors of the release, with the description of the reference."""
    if not has_port(release, Path(ROOT)):
        return []
    docs = {
        a["name"]: a.get("doc") or "" for a in load_reference() if a.get("cpu") == "cf"
    }
    return sorted(
        (
            {**a, "doc": docs.get(a["name"], "")}
            for a in load_port(release, Path(ROOT)).get("anchor", [])
            if a.get("cpu") == "cf" and a.get("kind") == "code"
        ),
        key=lambda a: (a["addr"], a["name"]),
    )


def _functions(
    db: sqlite3.Connection,
    image: str,
    content: reader_views.Content,
    anchors: list[dict[str, Any]],
) -> None:
    functions = db.execute(
        'SELECT entry, "end", name, namespace, size FROM functions WHERE image=? '
        "ORDER BY entry",
        (image,),
    ).fetchall()
    insns: dict[int, int] = dict(
        db.execute("SELECT entry, ninsn FROM func_hash WHERE image=?", (image,))
    )
    found: dict[int, str] = {}
    if _has(db, "function_names"):
        found = dict(
            db.execute(
                "SELECT entry, name FROM function_names WHERE image=? ORDER BY name DESC",
                (image,),
            )
        )
    carried: dict[int, tuple[str, str, int, str]] = {
        entry: (name, release_of(src), at, method)
        for entry, name, src, at, method in db.execute(
            "SELECT entry, name, from_image, from_entry, method FROM ported "
            "WHERE image=? ORDER BY name DESC",
            (image,),
        )
    }
    roles: dict[str, str] = {}
    if _has(db, "classes"):
        roles = dict(db.execute("SELECT name, role FROM classes"))
    else:
        content.missing["x_function.role"] = "no atlas: run fw build"
    pairs = _pairs(db, image, content)
    marks = cfdb.name_marks(image)

    # A declared name is an `.fn.` anchor at the entry; every anchor inside a function is evidence of it.
    entries = [f[0] for f in functions]
    declared: dict[int, dict[str, Any]] = {}
    for a in anchors:
        i = bisect.bisect_right(entries, a["addr"]) - 1
        if i < 0 or a["addr"] >= functions[i][1]:
            continue
        entry = entries[i]
        if a["addr"] == entry and ".fn." in a["name"]:
            declared.setdefault(entry, a)
        content.rows["x_evidence"].append(
            {
                "entry": entry,
                "kind": "declared",
                "text": ": ".join(filter(None, (a["name"], a["doc"]))),
                "ref": "ports/ at 0x%08x, mark %s" % (a["addr"], a.get("mark", "?")),
            }
        )

    for entry, _end, name, namespace, size in functions:
        row: dict[str, Any] = {
            "entry": entry,
            "size": size,
            "name": None,
            "label": None,
            "name_source": None,
            "mark": None,
            "carried_from_release": None,
            "carried_from_entry": None,
            "role": roles.get(namespace) or None,
            "text": None,
            "insns": insns.get(entry),
            "cost": None,
            "pair_release": None,
            "pair_entry": None,
        }
        ref, mark = None, ""
        if entry in declared:
            a = declared[entry]
            row.update(name=a["name"], name_source="declared")
            row["text"] = a["doc"] or None
            mark = a.get("mark", "")
        elif entry in found:
            row.update(name=found[entry], name_source="finding")
            ref = "tools/coldfire/cf_names*.py"
            mark = marks.get(found[entry], "")
        elif entry in carried:
            name, release, at, method = carried[entry]
            row.update(name=name, name_source="carried")
            row.update(carried_from_release=release, carried_from_entry=at)
            ref = "%s 0x%08x, %s" % (release, at, method)
        elif name and not name.startswith("FUN_"):
            # Thousands of these: name_source says all that is known.
            row.update(name=name, name_source="symbol")
        if row["name_source"]:
            row["mark"] = reader_views.mark_of(row["name_source"], mark)
        if entry in pairs:
            row["pair_release"], row["pair_entry"] = pairs[entry]
        if ref:
            content.rows["x_evidence"].append(
                {"entry": entry, "kind": "name", "text": row["name"], "ref": ref}
            )
        content.rows["x_function"].append(row)


def _pairs(
    db: sqlite3.Connection, image: str, content: reader_views.Content
) -> dict[int, tuple[str, int]]:
    """The paired function of the catalog; the matches table says which image it is in."""
    if not (_has(db, "catalog") and _has(db, "matches")):
        content.missing["x_function.pair_entry"] = "no paired catalog: fw build --other"
        return {}
    return {
        entry: (release_of(src), pair)
        for entry, src, pair in db.execute(
            "SELECT c.addr, m.src_image, c.pair_addr FROM catalog c JOIN matches m "
            "ON m.image=? AND m.dst_entry=c.addr AND m.src_entry=c.pair_addr "
            "ORDER BY m.src_image DESC",
            (image,),
        )
    }


def _kind(raw: str) -> str:
    """The kind of an edge from Ghidra's reference type, such as CONDITIONAL_COMPUTED_CALL."""
    kind = "call" if "CALL" in raw else "jump"
    return "indirect_" + kind if "COMPUTED" in raw else kind


def _edges(db: sqlite3.Connection, image: str, content: reader_views.Content) -> None:
    ranges = db.execute(
        'SELECT entry, "end" FROM functions WHERE image=? ORDER BY entry', (image,)
    ).fetchall()
    starts = [r[0] for r in ranges]

    def owner(address: int) -> int | None:
        i = bisect.bisect_right(starts, address) - 1
        return starts[i] if i >= 0 and address < ranges[i][1] else None

    for source, target, address, raw, site in db.execute(
        "SELECT DISTINCT from_func, to_func, to_addr, raw_kind, site FROM edges "
        "WHERE image=? ORDER BY site, to_func, to_addr",
        (image,),
    ):
        kind = _kind(raw)
        # Ghidra names no function for a target in its middle.
        if target is None and address is not None:
            target = owner(address)
        # A jump inside a function is no edge between functions; a call of itself is one.
        if source == target and not kind.endswith("call"):
            continue
        content.rows["x_edge"].append(
            {
                "from_entry": source,
                "to_entry": target,
                "to_addr": address,
                "kind": kind,
                "site": site,
            }
        )


def _strings(db: sqlite3.Connection, image: str, content: reader_views.Content) -> None:
    for address, entry, text in db.execute(
        "SELECT DISTINCT s.addr, d.func, s.text FROM strings s LEFT JOIN datarefs d "
        "ON d.image=s.image AND d.to_addr=s.addr WHERE s.image=? ORDER BY s.addr, d.func",
        (image,),
    ):
        content.rows["x_string"].append(
            {"address": address, "entry": entry, "text": text}
        )


def _parameters(db: sqlite3.Connection, content: reader_views.Content) -> None:
    if not _has(db, "params"):
        content.missing["x_parameter"] = "no parameter table: run fw build"
        return
    aliases = sharc_params.read_aliases()
    seen: set[str] = set()
    for page, name, short, mirror in db.execute(
        "SELECT owner_name, long_name, short_name, mirror_index FROM params "
        "WHERE IFNULL(owner_name, '')<>'' ORDER BY code"
    ):
        key = reader_views.parameter_id(page, name, mirror)
        if key in seen:
            continue
        seen.add(key)
        content.rows["x_parameter"].append(
            {
                "id": key,
                "page": page,
                "name": name,
                "short": short or None,
                "scope": "master" if page in sharc_params.MASTER_OWNERS else "track",
                "alias": aliases.get((page, name)),
            }
        )
    if not seen:
        content.missing["x_parameter"] = "the parameter table of this image is empty"
