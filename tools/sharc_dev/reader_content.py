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
from tools.sharc_dev import (
    sharc_names,
    sharc_observations,
    sharc_params,
    sharc_working_names,
)
from tools.sharc_dev.sharc_cost import fn_cost

L1_ALIAS = 0x28000000
NO_CATALOG = "no catalog yet: run fw build"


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
                "SELECT addr, known_name, name_source, role, name_text, pair_addr "
                "FROM catalog"
            )
        }
        row = db.execute(
            "SELECT value FROM function_index_meta WHERE key='pair_image'"
        ).fetchone()
        peer = row[0] if row and row[0] else None
    else:
        for column in ("name", "label", "role", "text", "pair_entry"):
            content.missing["x_function." + column] = NO_CATALOG
    if catalog and peer is None:
        content.missing["x_function.pair_entry"] = "no paired catalog: fw build --other"
    origins = _origins(db, image)
    for entry, insns in db.execute(
        "SELECT entry_sw, n_insns FROM functions WHERE image=? ORDER BY entry_sw",
        (image,),
    ).fetchall():
        name, source, role, text, pair = catalog.get(entry, (None,) * 5)
        label = None
        if source == "rule":
            name, label, source = None, name, None
        source = source and sharc_names.view_source(source)
        origin = origins.get(entry, (None, None))
        cost = fn_cost(db, image, entry, follow_calls=False).self_cost
        content.rows["x_function"].append(
            {
                "entry": entry,
                "size": sizes.get(entry),
                "name": name,
                "label": label,
                "name_source": source,
                "mark": reader_views.mark_of(source) if source else None,
                "carried_from_release": origin[0],
                "carried_from_entry": origin[1],
                "role": role,
                "text": text or None,
                "insns": insns,
                "cost": cost.value if cost.is_const else None,
                "pair_release": peer if pair is not None else None,
                "pair_entry": pair if peer else None,
            }
        )
    _say_missing_origins(image, peer, content)


def _say_missing_origins(
    image: str, peer: str | None, content: reader_views.Content
) -> None:
    """A catalog from before `name_origins` has carried names that do not say where from."""
    if all(
        row["carried_from_release"]
        for row in content.rows["x_function"]
        if row["name_source"] == "carried"
    ):
        return
    why = "an older catalog: uv run python -m tools.coldfire.fw build -i %s%s" % (
        image,
        " --other %s" % peer if peer else "",
    )
    for column in ("carried_from_release", "carried_from_entry"):
        content.missing["x_function." + column] = why


def _origins(db: sqlite3.Connection, image: str) -> dict[int, tuple[str, int]]:
    if not _has(db, "name_origins"):
        return {}
    return {
        entry: (release, at)
        for entry, release, at in db.execute(
            "SELECT function_sw, carried_from_release, carried_from_entry "
            "FROM name_origins WHERE image=?",
            (image,),
        )
    }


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
    """The combined answer per function and parameter, on a row per case."""
    if not _has(db, "observed"):
        return
    rows = sharc_observations.load(db)

    def keys(row: sharc_observations.Observation) -> list[str]:
        """The observed word by its names, and by its frame offset when the case says one."""
        names = sharc_observations.names_of(row.parameter)
        offset = sharc_observations.case_offset(row.case)
        known = list(parameters) if offset is None else at_offset.get(offset, [])
        return [
            k for k in known if (parameters[k]["page"], parameters[k]["name"]) in names
        ]

    for response in sharc_observations.responses(rows, keys):
        content.rows["x_responds"].extend(
            {
                "entry": response.function,
                "parameter_id": response.parameter,
                "case_id": case,
                "how": response.how,
                "first_ms": response.first_ms,
            }
            for case in response.cases
        )


def _evidence(
    db: sqlite3.Connection, image: str, content: reader_views.Content
) -> None:
    out = content.rows["x_evidence"]
    facts: list[tuple[int | None, str, str, str]] = []
    if _has(db, "observed"):
        rows = sharc_observations.load(db)
        facts += [
            (r.function, "observed", *sharc_observations.describe(r))
            for r in sharc_observations.responses(rows)
        ]
        facts += [
            (None, "observed", *fact) for fact in sharc_observations.no_effects(rows)
        ]
    facts += [
        (entry, "name", *fact)
        for entry, fact in sharc_working_names.beside_the_name(db).items()
    ]
    out.extend(
        {"entry": entry, "kind": kind, "text": text, "ref": ref}
        for entry, kind, text, ref in facts
    )
    if not _has(db, "function_anchors"):
        content.missing["x_evidence"] = NO_CATALOG
        return
    for entry, name, source, ref in db.execute(
        "SELECT addr, known_name, name_source, name_ref FROM catalog "
        "WHERE known_name IS NOT NULL ORDER BY addr"
    ):
        kind = "label" if source == "rule" else "name"
        source = sharc_names.view_source(source)
        out.append(
            {
                "entry": entry,
                "kind": kind,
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
