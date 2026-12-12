"""The declaration folder of the module contract, `sdk/decl/`, read for Python tools: the one reader of the folder in this language.

A caller names the concern it needs (`read(root, "limits.toml")`, `imports(root)`); nothing here merges the folder into one document.
"""

from __future__ import annotations

import tomllib
from pathlib import Path
from typing import Any

DECL = "sdk/decl"


def read(root: Path, file: str) -> dict[str, Any]:
    """A file of the folder, parsed: `version.toml`, `limits.toml`, `machine.toml`, `log.toml`, ..."""
    return tomllib.loads((root / DECL / file).read_text())


def imports(root: Path) -> list[dict[str, Any]]:
    """Every `[[import]]` of the contract, provider file by provider file (the table order is `imports/order.toml`, which this does not apply)."""
    out: list[dict[str, Any]] = []
    for path in sorted((root / DECL / "imports").glob("*.toml")):
        if path.name != "order.toml":
            out.extend(tomllib.loads(path.read_text()).get("import", []))
    return out
