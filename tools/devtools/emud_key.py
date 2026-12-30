"""The one Python door to the cache keys of tools/nx: `emud-key.mjs` (the coupled daemon) and `core-key.mjs` (the SHARC core library).

The keys, the file lists and the input audits are those scripts (their headers name the commands); callers pass a command and, for a
spec on stdin, a JSON-able value, and get the printed text back."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
NX = ROOT / "tools" / "nx"


def ask(script: str, args: list[str], spec: object | None = None) -> str:
    """The output of `node tools/nx/SCRIPT.mjs ARGS`, with SPEC as JSON on stdin; OSError carries the script's message."""
    done = subprocess.run(
        ["node", str(NX / f"{script}.mjs"), *args],
        input=None if spec is None else json.dumps(spec),
        cwd=ROOT, capture_output=True, text=True,
    )  # fmt: skip
    if done.returncode != 0:
        raise OSError(
            (done.stderr or done.stdout).strip() or f"{script} {args[0]} failed"
        )
    return done.stdout.strip()
