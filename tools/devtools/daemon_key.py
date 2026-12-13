"""Python side of the cache key of the coupled PGO `digi-emud` daemon and of the SHARC core library.

The key, the file lists and the input audit are `tools/nx/emud-key.mjs` (its header names the commands). This module
resolves what only the Python launchers know (the PGO profile, the generated core, `rustc -vV`, the build flags), hands
it to that CLI as JSON, and returns the answer.
"""

from __future__ import annotations

import json
import os
import subprocess
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
CLI = ROOT / "tools" / "nx" / "emud-key.mjs"
MANIFEST = "packages/emulator/control/Cargo.toml"
FEATURES = "sharc,play"
BIN = "digi-emud"


@dataclass
class Inputs:
    """What a build depends on: the repository files matching GLOBS (None: the daemon's source and recipe lists) except DROP, the
    FILES named here, the generated core directories, the PGO profile, `rustc -vV` and the flags."""

    rustc: str
    flags: dict[str, str]
    root: Path = ROOT
    globs: tuple[str, ...] | None = None
    drop: tuple[str, ...] = ()
    files: dict[str, Path] = field(default_factory=dict)
    gen_dirs: dict[str, Path] = field(default_factory=dict)
    profdata: Path | None = None

    def spec(self) -> str:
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


def _run(args: list[str], spec: str | None = None) -> str:
    done = subprocess.run(
        ["node", str(CLI), *args],
        input=spec, cwd=ROOT, capture_output=True, text=True,
    )  # fmt: skip
    if done.returncode != 0:
        raise OSError(
            (done.stderr or done.stdout).strip() or f"emud-key {args[0]} failed"
        )
    return done.stdout.strip()


def key_of(inputs: Inputs) -> str:
    return _run(["key"], inputs.spec())


def guest_key(inputs: Inputs, entry: Path, keep: str) -> str:
    """The key of a device test of KEEP, from the store ENTRY (its `engine-files.txt`)."""
    return _run(["guest-key", "--entry", str(entry), "--keep", keep], inputs.spec())


def audit(inputs: Inputs, depfile: Path, target: Path, daemon: bool = False) -> dict:
    """`{missing, control, crates, files, engineFiles}` of the dependency file DEPFILE (see emud-key.mjs); the lists are empty when complete."""
    args = ["audit", "--depfile", str(depfile), "--target-dir", str(target)]
    return json.loads(_run([*args, *(["--daemon"] if daemon else [])], inputs.spec()))


def inputs(device: str, environ: Mapping[str, str] | None = None) -> Inputs:
    """The inputs of the daemon build of DEVICE, resolved as tools/patchkit/pk_emud_pgo.py does."""
    from tools.emulator import digi_env, native_pgo
    from tools.patchkit import pk_emud_pgo

    environ = os.environ if environ is None else environ
    gen = pk_emud_pgo.generated_core(device)  # selects the profile only
    flags = {
        "device": device,
        "manifest": MANIFEST,
        "features": FEATURES,
        "triple": digi_env.TRIPLE,
        "profile": "release",
        "locked": "1",
        "bin": BIN,
        # digi_env reads only tools.rust from mise.toml; task edits do not affect the build.
        "toolchain": digi_env.TOOLCHAIN,
        "SHARC_REGIONBENCH_SOL": environ.get("SHARC_REGIONBENCH_SOL", ""),
    }
    files: dict[str, Path] = {}
    if sol := environ.get("SHARC_REGIONBENCH_SOL"):
        files["env:SHARC_REGIONBENCH_SOL"] = Path(sol)
    profile = native_pgo.current_profile(device, gen)
    profdata = Path(profile) if profile else None
    if profdata:
        flags["rustflags"] = native_pgo.profile_use_flags(
            f"<profdata sha256 {_sha256(profdata)}>", resolve=False
        )
    else:
        flags["rustflags"] = "plain"
    return Inputs(
        digi_env.rustc_version(),
        flags,
        # The developer guide is also excluded from the Nx daemon and gate inputs.
        drop=("packages/emulator/README.md",),
        files=files,
        profdata=profdata,
    )


def _sha256(path: Path) -> str:
    import hashlib

    return hashlib.sha256(path.read_bytes()).hexdigest()


def key(device: str) -> str:
    return key_of(inputs(device))


def main(argv: list[str] | None = None) -> int:
    import argparse

    from tools.firmware import device as device_files
    from tools.patchkit import pk_emud_pgo

    ap = argparse.ArgumentParser(
        description="Print the daemon key, or audit a kept dependency file."
    )
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("key").add_argument(
        "--device", required=True, choices=device_files.shorts()
    )
    audit_cmd = sub.add_parser("audit")
    audit_cmd.add_argument("--device", required=True, choices=device_files.shorts())
    audit_cmd.add_argument("--depfile", type=Path, required=True)
    audit_cmd.add_argument(
        "--target-dir",
        type=Path,
        help="cargo target dir (default: the device's pgo-emud dir)",
    )
    args = ap.parse_args(argv)
    if args.cmd == "key":
        print(key(args.device))
        return 0
    target = args.target_dir or pk_emud_pgo.target_dir(args.device)
    found = audit(inputs(args.device), args.depfile, target, daemon=True)
    for label in ("missing", "control", "crates"):
        for item in found[label]:
            print(f"{label}: {item}")
    return 1 if any(found[k] for k in ("missing", "control", "crates")) else 0


if __name__ == "__main__":
    raise SystemExit(main())
