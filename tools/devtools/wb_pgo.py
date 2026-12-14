"""Python side of `wb pgo` (tools/devtools/wb_pgo.mjs): the one owner of the PGO key, store and resolution is TypeScript.

The Python launchers ask it for the decision of a build (`resolve`), the state of a profile (`check`), the key a training records (`key`)
and the store record of a key (`record`); they hold no copy of the key or of the policy.
"""

from __future__ import annotations

import json
import os
import subprocess
from collections.abc import Mapping
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
CLI = ROOT / "tools" / "devtools" / "wb_pgo.mjs"


def _run(
    args: list[str], environ: Mapping[str, str] | None = None
) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["node", str(CLI), *args],
        cwd=ROOT,
        env=dict(os.environ if environ is None else environ),
        capture_output=True,
        text=True,
        check=False,
    )


def _json(args: list[str], environ: Mapping[str, str] | None = None) -> dict:
    """The JSON a command prints; a failure without JSON (a stale Cargo.lock, a vanished tree) is the command's message."""
    done = _run([*args, "--format", "json"], environ)
    try:
        return json.loads(done.stdout)
    except ValueError:
        raise SystemExit(
            (done.stderr or done.stdout).strip().removeprefix("wb pgo: ")
            or f"wb pgo {args[0]} failed"
        ) from None


def _gens(gen: Path | str | None, gen2: Path | str | None) -> list[str]:
    return [
        *(["--gen", str(gen)] if gen else []),
        *(["--gen2", str(gen2)] if gen2 else []),
    ]


def resolve(
    device: str,
    environ: Mapping[str, str] | None = None,
    gen: Path | str | None = None,
    gen2: Path | str | None = None,
    daemon: bool = False,
) -> dict:
    """The decision for a build of DEVICE: `{state, detail, profile, flags, warning, error, info}` (tools/devtools/pgo/profile-resolver.mjs).
    DAEMON: keyed with the core of the patchkit daemon of DEVICE."""
    return _json(
        [
            "resolve",
            "--device",
            device,
            *_gens(gen, gen2),
            *(["--daemon"] if daemon else []),
        ],
        environ,
    )


def cores(
    device: str, environ: Mapping[str, str] | None = None
) -> tuple[Path, Path | None]:
    """The generated core(s) a profile of DEVICE is keyed with: (core, second core of `both` or None). SystemExit names the fix of a missing core."""
    found = _json(["cores", "--device", device], environ)
    return Path(found["gen"]), Path(found["gen2"]) if found.get("gen2") else None


def check(
    device: str, gen: Path | str | None = None, gen2: Path | str | None = None
) -> dict:
    """`{status, detail, profile, desktopChanged}`: ok, stale or missing for this tree's key, whatever the opt-outs say."""
    return _json(["check", "--device", device, *_gens(gen, gen2)])


def key(
    device: str, gen: Path | str | None = None, gen2: Path | str | None = None
) -> dict:
    """What a training of DEVICE records: `{key, components, files, packages, desktop}`."""
    return _json(["key", "--device", device, *_gens(gen, gen2)])


def record(device: str, key_: str | None = None) -> dict:
    """`{record, profile}`: the store record of KEY, else the newest one (`record` is None without any)."""
    return _json(["record", "--device", device, *(["--key", key_] if key_ else [])])


def use_flags(profile: str | Path, stand_in: bool = False) -> str:
    """The RUSTFLAGS text of a build that uses PROFILE; STAND_IN: PROFILE names no file (a cache key)."""
    done = _run(["flags", str(profile), *(["--stand-in"] if stand_in else [])])
    if done.returncode != 0:
        raise SystemExit(done.stderr.strip() or "wb pgo flags failed")
    return done.stdout.strip()


def link_current(device: str) -> None:
    """Point `current.profdata` of DEVICE at its newest usable profile."""
    done = _run(["link-current", "--device", device])
    print(done.stdout.strip())
    if done.returncode != 0:
        raise SystemExit(done.stderr.strip() or "wb pgo link-current failed")


def build_daemon(device: str) -> Path:
    """The profile-guided `digi-emud` of the patchkit proofs, built when stale (tools/devtools/pgo/daemon-build.mjs). SystemExit names the fix.
    The build output streams to this process's stderr as it happens (the node side forwards each line of cargo); only the printed path is captured."""
    done = subprocess.run(
        ["node", str(CLI), "build", "--target", "daemon", "--device", device],
        cwd=ROOT,
        stdout=subprocess.PIPE,
        text=True,
        check=False,
    )
    if done.returncode != 0:
        raise SystemExit(f"wb pgo build --target daemon --device {device} failed")
    return Path(done.stdout.strip().splitlines()[-1])


def daemon_path(device: str) -> Path | None:
    """Where `build_daemon` leaves the binary of DEVICE (it may not exist yet); None for a device with no PGO target."""
    done = _run(["build", "--target", "daemon", "--device", device, "--path"])
    if done.returncode != 0:
        raise SystemExit(
            (done.stderr or done.stdout).strip().removeprefix("wb pgo: ")
            or "wb pgo build failed"
        )
    lines = done.stdout.strip().splitlines()
    return Path(lines[-1]) if lines else None
