"""What a .dkm takes of the device (arena, DSP area, claims on pools), inferred from the file's own contents.

There is one implementation, in Rust (`packages/dkheader`): the DIGIKIT menu runs it on the card's files, patchkit and its wasm run it on the host.
This module asks the patchkit command line (`patchkit needs --json FILE...`); it computes nothing itself. The fields are `file_size`, the memory
(`ARENA`, `ARENA_XFER`, `DSP_AREA`, `DSP_ALIGN`) and `claims`: one `{owner, pool, units}` per pool the file claims (name hashes; `claim_of` reads one by `<owner>.<name>`), the
input of the fit rule. The fit rule is in Rust too (`runtime/core/fit`, the code the DIGIKIT menu runs): `fit` asks `patchkit fit --json -`.

    needs = dkneeds.needs_of(data)          # raises NeedsError: the loader would refuse the file
    header = dkneeds.header_of(data)        # the decoded header (name, role, group, table), or None for bytes that are no .dkm
    many = dkneeds.needs_many([a, b, c])    # one process for all: each a dict, or None for a file with no needs
    got = dkneeds.fit(pools, [needs])       # {"each": [short or None], "set": ..., "line": ...}; short["describe"] is the line for a person
"""

from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path
from typing import Any

Needs = dict[str, Any]
Pool = dict[str, Any]

ROOT = Path(__file__).resolve().parents[2]


def pool_hash(s: str) -> int:
    """The name hash of the runtime and the tools (FNV-1a, 32 bits): `dkheader::name_hash`."""
    h = 0x811C9DC5
    for c in s.encode():
        h = ((h ^ c) * 0x01000193) & 0xFFFFFFFF
    return h


def split_id(pool_id: str) -> tuple[int, int]:
    """The owner and name hashes of the pool `<owner>.<name>` (`core.arena`, `machines.types`)."""
    owner, _, name = pool_id.partition(".")
    return pool_hash(owner), pool_hash(name)


def claim_of(needs: Needs, pool_id: str) -> int:
    """The units NEEDS claims of the pool `<owner>.<name>` (0 when it lists none)."""
    owner, name = split_id(pool_id)
    return sum(
        c["units"] for c in needs["claims"] if (c["owner"], c["pool"]) == (owner, name)
    )


def pool(
    pool_id: str, limit: int, used: int = 0, largest: int = 0, **extra: Any
) -> Pool:
    """A pool of a device as the fit takes it: the CAPACITY entry of `<owner>.<name>` (`extra`: `scale`, `parentOwner`, `parentName`, `title`, `label`)."""
    owner, name = split_id(pool_id)
    return {
        "owner": owner,
        "name": name,
        "limit": limit,
        "used": used,
        "largest": largest,
        **extra,
    }


def pool_of(pools: list[Pool], pool_id: str) -> Pool | None:
    """The pool `<owner>.<name>` of a CAPACITY reply, or None when the device does not report it."""
    owner, name = split_id(pool_id)
    return next((p for p in pools if (p["owner"], p["name"]) == (owner, name)), None)


def with_catalogue(pools: list[Pool], voices: int | None = None) -> list[Pool]:
    """POOLS with the words and the shape the generated catalogue (`sdk/gen/catalogue.json`) gives each pool it knows: `title`, `label`, and for a pool whose largest claim
    counts for every voice the `scale` (VOICES, the device's DSP voices; without it the pool stays a sum) and the pool it draws from (`parentOwner`, `parentName`)."""
    doc = json.loads((ROOT / "sdk/gen/catalogue.json").read_text())
    known: dict[tuple[int, int], dict[str, Any]] = {}
    for c in doc["core"]:
        known[(int(c["owner_hash"], 16), int(c["hash"], 16))] = c
    for svc in doc["services"]:
        for p in svc["pools"]:
            known[(int(svc["hash"], 16), int(p["hash"], 16))] = p
    out = []
    for p in pools:
        c = known.get((p["owner"], p["name"]))
        q = dict(p)
        if c:
            q.setdefault("title", c.get("title"))
            q.setdefault("label", c.get("label"))
            if c.get("aggregate") == "max" and voices:
                q["scale"] = voices
            if c.get("draws_from"):
                q["parentOwner"], q["parentName"] = split_id(c["draws_from"])
        out.append(q)
    return out


class NeedsError(Exception):
    """A file that has no needs: the runtime would refuse it (not a .dkm of this format, or a table that does not fit)."""


def header_of(data: bytes) -> dict[str, Any] | None:
    """The header and header table of DATA (a .dkm, .dks or port file, or a prefix that holds them) as `patchkit decode --json -` gives them: `name`, `role`, `group`,
    `table` (needs, claims, key groups, provides, pools, labels) and the rest of `packages/patchkit-module/src/header_decode.rs`. None for bytes that are not a file of the format."""
    from tools.patchkit import patchkit

    r = subprocess.run(
        [str(patchkit.binary()), "decode", "--json", "-"],
        input=data,
        capture_output=True,
    )
    try:
        out = json.loads(r.stdout)["-"]
    except (json.JSONDecodeError, KeyError) as e:
        raise NeedsError(f"patchkit decode: {r.stderr.decode().strip() or e}") from e
    return None if "error" in out else out


def needs_many(files: list[bytes]) -> list[Needs | None]:
    """The needs of each file, from one `patchkit needs --json` run; None for a file that has none."""
    if not files:
        return []
    from tools.patchkit import patchkit

    with tempfile.TemporaryDirectory(prefix="dkheader-") as d:
        paths = []
        for i, data in enumerate(files):
            p = Path(d) / f"{i}.dkm"
            p.write_bytes(data)
            paths.append(str(p))
        r = subprocess.run(
            [str(patchkit.binary()), "needs", "--json", *paths],
            capture_output=True,
            text=True,
        )
    try:
        out = json.loads(r.stdout)
    except json.JSONDecodeError as e:
        raise NeedsError(f"patchkit needs: {r.stderr.strip() or e}") from e
    return [None if "error" in out[p] else out[p] for p in paths]


def needs_of(data: bytes) -> Needs:
    """The needs of the file DATA (a whole .dkm). Raises `NeedsError` with the loader-side reason for a file that has none."""
    from tools.patchkit import patchkit

    r = subprocess.run(
        [str(patchkit.binary()), "needs", "--json", "-"],
        input=data,
        capture_output=True,
    )
    try:
        out = json.loads(r.stdout)["-"]
    except (json.JSONDecodeError, KeyError) as e:
        raise NeedsError(f"patchkit needs: {r.stderr.decode().strip() or e}") from e
    if "error" in out:
        raise NeedsError(out["error"])
    return out


def fit(pools: list[Pool], needs: list[Needs], empty: bool = False) -> dict[str, Any]:
    """The fit rule (`patchkit fit --json -`, runtime/core/fit) for NEEDS against POOLS (the entries of `Uploader.capacity()` or `pool(...)`, with `with_catalogue` for the
    words and shapes). EMPTY first makes POOLS those of a runtime that has loaded nothing (the next boot).

    Returns `{"each": [...], "set": ..., "line": ...}`: `each` is per need, None or the short pool when that need alone does not fit; `set` is
    None when the needs fit in turn (the sum rule: fragmentation is not modelled, so it is conservative), else the first short pool with its
    `index`; `line` is the load line (`DSP 52% CPU 1%`). A short pool is `{owner, pool, need, free, text, brief, describe, describe_by}`: `text`
    is what the device shows, `describe` is `DSP memory 400 KiB needed, 254 KiB free`. A pool that POOLS lacks is not judged."""
    from tools.patchkit import patchkit

    req = {"pools": pools, "needs": needs, "empty": empty}
    r = subprocess.run(
        [str(patchkit.binary()), "fit", "--json", "-"],
        input=json.dumps(req).encode(),
        capture_output=True,
    )
    try:
        out = json.loads(r.stdout)
    except json.JSONDecodeError as e:
        raise NeedsError(f"patchkit fit: {r.stderr.decode().strip() or e}") from e
    return out
