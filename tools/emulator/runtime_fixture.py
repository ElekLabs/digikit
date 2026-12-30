"""Runtime replay fixtures: `out/fixtures/runtime/<device>/`, made by `mise run perf:fixture -- --device DEV`.

A fixture is a booted runtime (firmware, DSP image and state, ColdFire snapshot, optional card) with a `provenance.json` of the
SHA-256 of each file. The PGO training of the two-core build (tools/emulator/pgo_workload.py) and the fast-region ranking
(tools/devtools/fast_roots.py) replay them.
"""

from __future__ import annotations

import dataclasses
import hashlib
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]

FIXTURE_ROOT = ROOT / "out" / "fixtures" / "runtime"
FIXTURE_FILES = ("firmware", "dsp_image", "dsp_state", "cf_snapshot", "card")
RESET_FIXTURE_DIR = FIXTURE_ROOT / "dn2-reset"


def sha256_file(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


@dataclasses.dataclass(frozen=True)
class Fixture:
    device: str
    directory: pathlib.Path
    files: dict[str, pathlib.Path | None]
    provenance: dict[str, object]

    def record(self) -> dict[str, object]:
        """What the profile record keeps of the fixture."""
        return {
            "device": self.device,
            "directory": str(self.directory),
            "firmware_version": self.provenance.get("firmware_version"),
            "patch_set": self.provenance.get("patch_set"),
            "sha256": self.provenance["sha256"],
            "source_head": self.provenance.get("source_head"),
            "created": self.provenance.get("created"),
        }

    def input_args(self) -> tuple[str, ...]:
        paths = self.files
        return (
            "--syx", str(paths["firmware"]),
            "--dsp-image", str(paths["dsp_image"]),
            "--dsp-state", str(paths["dsp_state"]),
            "--cf-snapshot", str(paths["cf_snapshot"]),
            *(("--card-image", str(paths["card"])) if paths["card"] else ()),
        )  # fmt: skip


def load_fixture(device: str, directory: pathlib.Path | str | None = None) -> Fixture:
    """Read a runtime fixture and check every file against the SHA-256 of its provenance.json."""
    directory = pathlib.Path(directory) if directory else FIXTURE_ROOT / device
    hint = f"`mise run perf:fixture -- --device {device}`"
    try:
        provenance = json.loads((directory / "provenance.json").read_text())
    except (OSError, ValueError) as exc:
        raise SystemExit(
            f"no runtime fixture for {device.upper()} at {directory} ({exc}); make it with {hint}"
        ) from exc
    if provenance.get("schema") != 1 or provenance.get("device") != device:
        raise SystemExit(
            f"{directory}/provenance.json is not a schema 1 fixture of {device.upper()}; remake it with {hint}"
        )
    files: dict[str, pathlib.Path | None] = {}
    for key in FIXTURE_FILES:
        name = provenance["files"].get(key)
        if name is None and key == "card":
            files[key] = None
            continue
        path = directory / str(name)
        if not name or not path.is_file():
            raise SystemExit(
                f"fixture file {key} is missing in {directory}; remake it with {hint}"
            )
        if sha256_file(path) != provenance["sha256"].get(key):
            raise SystemExit(
                f"fixture file {path} does not match its provenance sha256; remake it with {hint}"
            )
        files[key] = path
    return Fixture(device, directory, files, provenance)


def load_reset_fixture(directory: pathlib.Path | None = None) -> Fixture | None:
    """The DN2 reset-state fixture (the state after a guest soft reset, which users run), or None when there is none.

    A fixture that is present but does not match its provenance is an error, like the others, so the workload identity
    never depends on a silently skipped input."""
    directory = directory or RESET_FIXTURE_DIR
    try:
        provenance = json.loads((directory / "provenance.json").read_text())
    except (OSError, ValueError):
        return None
    if provenance.get("state") != "reset":
        return None
    return load_fixture("dn2", directory)
