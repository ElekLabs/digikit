"""Python client of `tools/nx/emud-key.mjs`: the cache key of the coupled PGO `digi-emud` daemon and of the SHARC core library.

The key, the file lists and the input audit are that CLI (its header names the commands). The daemon of a device resolves its own
inputs there (`Inputs(device=...)`: the PGO profile through tools/devtools/pgo, `rustc -vV`, the build flags); a core library key
(tools/devtools/core_store.py) hands its resolved inputs over as JSON.
"""

from __future__ import annotations

import json
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
CLI = ROOT / "tools" / "nx" / "emud-key.mjs"


@dataclass
class Inputs:
    """What a build depends on: the repository files matching GLOBS (None: the daemon's source and recipe lists) except DROP, the
    FILES named here, the generated core directories, the PGO profile, `rustc -vV` and the flags. With DEVICE the CLI resolves all
    of it for the daemon build of that device (the other fields are not used)."""

    rustc: str = ""
    flags: dict[str, str] = field(default_factory=dict)
    device: str | None = None
    root: Path = ROOT
    globs: tuple[str, ...] | None = None
    drop: tuple[str, ...] = ()
    files: dict[str, Path] = field(default_factory=dict)
    gen_dirs: dict[str, Path] = field(default_factory=dict)
    profdata: Path | None = None

    def spec(self) -> str | None:
        if self.device:
            return None
        return json.dumps(
            {
                "root": str(self.root),
                "globs": self.globs,
                "drop": self.drop,
                "files": {n: str(p) for n, p in self.files.items()},
                "gen": {n: str(p) for n, p in self.gen_dirs.items()},
                "profdata": str(self.profdata) if self.profdata else None,
                "rustc": self.rustc,
                "flags": self.flags,
            }
        )


def _run(args: list[str], inputs: Inputs) -> str:
    spec = inputs.spec()
    device = ["--device", inputs.device] if inputs.device else []
    done = subprocess.run(
        ["node", str(CLI), *args, *device],
        input=spec, cwd=ROOT, capture_output=True, text=True,
    )  # fmt: skip
    if done.returncode != 0:
        raise OSError(
            (done.stderr or done.stdout).strip() or f"emud-key {args[0]} failed"
        )
    return done.stdout.strip()


def key_of(inputs: Inputs) -> str:
    return _run(["key"], inputs)


def guest_key(inputs: Inputs, entry: Path, keep: str) -> str:
    """The key of a device test of KEEP, from the store ENTRY (its `engine-files.txt`)."""
    return _run(["guest-key", "--entry", str(entry), "--keep", keep], inputs)


def audit(inputs: Inputs, depfile: Path, target: Path, daemon: bool = False) -> dict:
    """`{missing, control, crates, files, engineFiles}` of the dependency file DEPFILE (see emud-key.mjs); the lists are empty when complete."""
    args = ["audit", "--depfile", str(depfile), "--target-dir", str(target)]
    return json.loads(_run([*args, *(["--daemon"] if daemon else [])], inputs))
