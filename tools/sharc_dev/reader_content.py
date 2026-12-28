"""The reader views (tools/firmware/reader_views.py) of a SHARC database, from its own tables.

The database builder and the catalog each call `publish` after they write, so the views show what is there
at that moment: names, roles, parameters and resolved indirect targets come with the catalog.
"""

from __future__ import annotations

import bisect
import sqlite3
from typing import Any

from tools.firmware import reader_views
from tools.firmware.query_db import _has
from tools.sharc_dev import sharc_observed, sharc_params
from tools.sharc_dev.sharc_cost import fn_cost

L1_ALIAS = 0x28000000
NO_CATALOG = "no catalog yet: run fw build"
# The catalog's names of the sources (tools/sharc_dev/sharc_names.py) that readers know by another word.
_SOURCES = {"port": "declared"}


def publish(db: sqlite3.Connection) -> None:
    """Write the views inside the caller's transaction."""
    reader_views.publish(db, collect)


def collect(db: sqlite3.Connection) -> reader_views.Content:
    (image,) = db.execute("SELECT image FROM meta LIMIT 1").fetchone()
    meta = dict(db.execute("SELECT key, value FROM meta WHERE image=?", (image,)))
    content = reader_views.Content(
        {
            "cpu": "sharc",
            "core": "dsp",
            "release": image,
            "image_sha256": meta.get("image_sha256", ""),
            "build_date": meta.get("build_time", ""),
        }
    )
    _functions(db, image, content)
    _edges(db, image, content)
    _parameters(db, image, content)
    _evidence(db, image, content)
    _strings(db, image, content)
    return content


def _functions(
    db: sqlite3.Connection, image: str, content: reader_views.Content
) -> None:
    sizes: dict[int, int] = dict(
        db.execute("SELECT entry_sw, byte_len FROM func_hash WHERE image=?", (image,))
    )
    catalog: dict[int, tuple[Any, ...]] = {}
    peer = None
    if _has(db, "catalog") and _has(db, "function_index_meta"):
        catalog = {
            row[0]: row[1:]
            for row in db.execute(
                "SELECT addr, known_name, name_source, name_mark, role, name_text, "
                "pair_addr FROM catalog"
            )
        }
        row = db.execute(
            "SELECT value FROM function_index_meta WHERE key='pair_image'"
        ).fetchone()
        peer = row[0] if row and row[0] else None
    else:
        for column in ("name", "role", "text", "pair_entry"):
            content.missing["x_function." + column] = NO_CATALOG
    if catalog and peer is None:
        content.missing["x_function.pair_entry"] = "no paired catalog: fw build --other"
    for entry, insns in db.execute(
        "SELECT entry_sw, n_insns FROM functions WHERE image=? ORDER BY entry_sw",
        (image,),
    ).fetchall():
        name, source, mark, role, text, pair = catalog.get(entry, (None,) * 6)
        cost = fn_cost(db, image, entry, follow_calls=False).self_cost
        content.rows["x_function"].append(
            {
                "entry": entry,
                "size": sizes.get(entry),
                "name": name,
                "name_source": _SOURCES.get(source, source),
                "name_mark": mark,
                "role": role,
                "text": text or None,
                "insns": insns,
                "cost": cost.value if cost.is_const else None,
                "pair_release": peer if pair is not None else None,
                "pair_entry": pair if peer else None,
            }
        )


def _edges(db: sqlite3.Connection, image: str, content: reader_views.Content) -> None:
    ranges = db.execute(
        "SELECT entry_sw, end_sw FROM functions WHERE image=? ORDER BY entry_sw",
        (image,),
    ).fetchall()
    starts = [r[0] for r in ranges]

    def owner(address: int) -> int | None:
        i = bisect.bisect_right(starts, address) - 1
        return starts[i] if i >= 0 and address < ranges[i][1] else None

    edges: set[tuple[int | None, int | None, str, int]] = set()

    def add(source: int | None, address: int | None, kind: str, site: int) -> None:
        edges.add((source, address, kind, site))

    # The catalog writes the targets of a jump or call table as edges too (sharc_jumps.py);
    # those sites come from indirect_jumps, which says that they are indirect.
    indirect = _has(db, "indirect_jumps")
    own = (
        "AND from_sw NOT IN (SELECT sw FROM indirect_jumps WHERE image=edges.image)"
        if indirect
        else ""
    )
    for source, address, kind, site in db.execute(
        "SELECT from_function, to_sw, kind, from_sw FROM edges "
        "WHERE image=? AND kind IN ('call','jump','cond_jump') " + own,
        (image,),
    ):
        add(source, address, "call" if kind == "call" else "jump", site)
    if indirect:
        for source, site, kind, targets in db.execute(
            "SELECT function_sw, sw, kind, targets FROM indirect_jumps "
            "WHERE image=? AND kind IN ('call','jump')",
            (image,),
        ):
            found: list[int | None] = [
                int(t, 16) for t in (targets or "").split(",") if t
            ]
            for address in found or [None]:
                add(source, address, "indirect_" + kind, site)
    else:
        content.missing["x_edge.indirect"] = (
            "indirect calls and jumps are not told apart: " + NO_CATALOG
        )
        for source, site in db.execute(
            "SELECT from_function, from_sw FROM edges WHERE image=? AND kind='indirect'",
            (image,),
        ):
            add(source, None, "indirect_jump", site)
    for source, address, kind, site in sorted(
        edges, key=lambda e: (e[3], e[2], e[1] or 0, e[0] or 0)
    ):
        target = None if address is None else owner(address)
        # A jump inside a function is no edge between functions; a call of itself is one.
        if target is not None and source == target and kind.endswith("jump"):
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


def _parameters(
    db: sqlite3.Connection, image: str, content: reader_views.Content
) -> None:
    if not _has(db, "frame_params"):
        why = "no parameter table: " + (
            "build the ColdFire database of the release, then fw build"
            if _has(db, "catalog")
            else NO_CATALOG
        )
        for view in ("x_parameter", "x_reads", "x_responds"):
            content.missing[view] = why
        return
    aliases = sharc_params.read_aliases()
    parameters: dict[str, dict[str, Any]] = {}
    at_offset: dict[int, list[str]] = {}
    for offset, page, name, short, scope, mirror in db.execute(
        'SELECT "offset", page, parameter, short_name, scope, mirror_index '
        'FROM frame_params WHERE image=? ORDER BY "offset", page, parameter',
        (image,),
    ):
        key = reader_views.parameter_id(page, name, mirror)
        at_offset.setdefault(offset, []).append(key)
        parameters.setdefault(
            key,
            {
                "id": key,
                "page": page,
                "name": name,
                "short": short or None,
                "scope": scope,
                "alias": aliases.get((page, name)),
            },
        )
    content.rows["x_parameter"].extend(parameters.values())
    reads = {
        (entry, key)
        for entry, offset in db.execute(
            'SELECT function_sw, "offset" FROM param_reads WHERE image=?', (image,)
        )
        for key in at_offset.get(offset, ())
    }
    for entry, key in sorted(reads):
        content.rows["x_reads"].append(
            {
                "entry": entry,
                "parameter_id": key,
                "how": "direct load of its frame word",
            }
        )
    _responds(db, parameters, at_offset, content)


def _responds(
    db: sqlite3.Connection,
    parameters: dict[str, dict[str, Any]],
    at_offset: dict[int, list[str]],
    content: reader_views.Content,
) -> None:
    """One row per observation and parameter: the observed word by its names, and by its frame offset when
    the case says one."""
    if not _has(db, "observed"):
        return
    found: dict[tuple[int, str, str, str], float | None] = {}
    for row in sharc_observed.load(db):
        how = {"derive": "derives", "signal": "signal"}.get(row.cls)
        if how is None or row.function is None:
            continue
        names = sharc_observed.names_of(row.parameter)
        offset = sharc_observed.case_offset(row.case)
        keys = (
            [k for keys in at_offset.values() for k in keys]
            if offset is None
            else at_offset.get(offset, [])
        )
        for key in keys:
            if (parameters[key]["page"], parameters[key]["name"]) in names:
                found[(row.function, key, how, row.case)] = row.first_ms
    for (entry, key, how, case), first_ms in sorted(found.items()):
        content.rows["x_responds"].append(
            {
                "entry": entry,
                "parameter_id": key,
                "how": how,
                "first_ms": first_ms,
                "case_id": case,
            }
        )


def _evidence(
    db: sqlite3.Connection, image: str, content: reader_views.Content
) -> None:
    out = content.rows["x_evidence"]
    if _has(db, "observed"):
        rows = sharc_observed.load(db)
        facts: list[tuple[int | None, str, str]] = [
            (r.function, r.text(), r.ref()) for r in sharc_observed.responses(rows)
        ]
        facts += [(None, text, ref) for text, ref in sharc_observed.no_effects(rows)]
        out.extend(
            {"entry": entry, "kind": "observed", "text": text, "ref": ref}
            for entry, text, ref in facts
        )
    if not _has(db, "function_anchors"):
        content.missing["x_evidence"] = NO_CATALOG
        return
    for entry, name, source, ref in db.execute(
        "SELECT addr, known_name, name_source, name_ref FROM catalog "
        "WHERE known_name IS NOT NULL ORDER BY addr"
    ):
        source = _SOURCES.get(source, source)
        out.append(
            {
                "entry": entry,
                "kind": "name",
                "text": name,
                "ref": "%s: %s"
                % (source, "finding " + ref if source == "finding" else ref),
            }
        )
    for entry, site, name, mark, text in db.execute(
        "SELECT function_sw, site_sw, name, mark, description FROM function_anchors "
        "ORDER BY function_sw, site_sw, name"
    ):
        out.append(
            {
                "entry": entry,
                "kind": "declared",
                "text": ": ".join(filter(None, (name, text))),
                "ref": "ports/ at 0x%06x, mark %s" % (site, mark),
            }
        )
    for entry, summary, evidence, author in db.execute(
        "SELECT function_sw, summary, evidence, author FROM function_notes "
        "WHERE image=? ORDER BY function_sw",
        (image,),
    ):
        out.append(
            {
                "entry": entry,
                "kind": "note",
                "text": summary or "",
                "ref": ", ".join(filter(None, (author, evidence))),
            }
        )


def _strings(db: sqlite3.Connection, image: str, content: reader_views.Content) -> None:
    for address, entry, text in db.execute(
        "SELECT DISTINCT s.byte_addr, i.function_sw, s.text FROM strings s "
        # Code names a byte of internal memory with or without the alias base.
        "LEFT JOIN dataref d ON d.image=s.image AND d.value IN (s.byte_addr, s.byte_addr-?) "
        "LEFT JOIN insn i ON i.image=d.image AND i.sw=d.sw "
        "WHERE s.image=? ORDER BY s.byte_addr, i.function_sw",
        (L1_ALIAS, image),
    ):
        content.rows["x_string"].append(
            {"address": address, "entry": entry, "text": text}
        )
