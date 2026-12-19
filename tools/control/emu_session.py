"""One daemon on one cell, as the patchkit tools drive it: the `Session` (spawn, load the image, reset to the ready state,
health, panel input, golden and state checks), its cell, goldens and boot-cache helpers, and the inputs it needs (the stock
firmware and its ready directory, the `digi-emud` binary, run directories). Moved unchanged out of pk_harness.py, which keeps
the tours, the cell matrix and the CLI."""

from __future__ import annotations

import contextlib
import hashlib
import json
import math
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent

from tools import python_env  # noqa: E402
from tools.control.digi_client import Emu, EmuError  # noqa: E402
from tools.devtools import pid_dirs, size_cap, wb_pgo  # noqa: E402
from tools.emulator import card_check  # noqa: E402
from tools.firmware import config  # noqa: E402
from tools.patchkit import pk_device, pk_dsp_budget, pk_hostdir  # noqa: E402

OUT = ROOT / "out" / "runs" / "patchkit"


GOLDENS = ROOT / "tests" / "patchkit" / "smoke" / "goldens.json"


DEFAULT_STALL_MS = 1000


SHARED_CACHE = (
    ROOT / "out" / "runs" / ".cache"
)  # boot pairs and cards shared by the daemons of all proof runs


# The last passing OLED frame of each golden, kept locally (never committed: it is firmware output): `<cell>/<segment>/<name>.<sha256>.oled`,
# the raw 1024 bytes. A mismatch is explained against it (`frame_diff`).
SMOKE_FRAMES = ROOT / "out" / "cache" / "smoke-frames"


# firmware: (device, version) -> base .syx and the ready directory (override: DIGI_PK_READY_<DEV>_<VER>); the firmwares that
# have a port in devices/*.toml. DT2 1.17 and DN2 1.12 use `[acceptance] ready_dir` of their device files (written by
# `mise run emu:ready`); DN2 1.11 is a patch port with its own dir.
FIRMWARE: dict[tuple[str, str], dict[str, str]] = {
    (short, version): {"syx": syx, "ready": pk_device.ready_dir(short, version)}
    for (short, version), syx in pk_device.port_firmware().items()
}


class HarnessError(RuntimeError):
    """A setup problem (missing input, bad step): not a firmware verdict."""


class LoadFailure(Exception):
    """The image did not come up (cold boot fault, loader refusal): a verdict on the image."""


@dataclass
class Cell:
    device: str
    firmware: str
    modules: list[str] = field(default_factory=list)
    stall_ms: int = DEFAULT_STALL_MS

    @property
    def modset(self) -> str:
        return "+".join(sorted(self.modules)) or "stock"

    @property
    def name(self) -> str:
        return f"{self.device}-{self.firmware}:{self.modset}"

    @property
    def slug(self) -> str:
        return re.sub(r"[^A-Za-z0-9.+-]+", "_", self.name)

    @property
    def golden_prefix(self) -> str:
        return f"{self.device}-{self.firmware}/{self.modset}"


def firmware_inputs(cell: Cell) -> tuple[Path, Path]:
    """(base .syx, ready directory), checked: the ready state must be fresh and belong to the .syx."""
    try:
        spec = FIRMWARE[(cell.device, cell.firmware)]
    except KeyError:
        raise HarnessError(
            f"no firmware entry for {cell.device} {cell.firmware}"
        ) from None
    syx = config.stock(spec["syx"])
    env = os.environ.get(
        f"DIGI_PK_READY_{cell.device.upper()}_{cell.firmware.replace('.', '')}"
    )
    ready = Path(env) if env else ROOT / spec["ready"]
    if not syx.is_file():
        raise HarnessError(f"{syx} is missing")
    try:
        source = json.loads((ready / "SOURCE.json").read_text())
    except (OSError, ValueError):
        raise HarnessError(
            f"{ready}: no SOURCE.json; build it with `uv run python -m tools.emulator.ready {cell.device} "
            f"--syx {syx.name} --out {ready} --force`"
        ) from None
    if source.get("intc_force") is not False:
        raise HarnessError(
            f"{ready}: built before the INTC-force fix (no intc_force: false); rebuild with tools/emulator/ready.py --force"
        )
    if source.get("syx_sha256") != hashlib.sha256(syx.read_bytes()).hexdigest():
        raise HarnessError(f"{ready} was built from another .syx than {syx.name}")
    for name in (
        "digi-audio-dn2-image.bin",
        "digi-audio-m5.snap",
        "digi-audio-m5.snap.dsp",
    ):
        if not (ready / name).is_file():
            raise HarnessError(f"{ready}/{name} is missing")
    return syx, ready


_BINARIES: dict[tuple[str, bool], Path] = {}


def daemon_binary(device: str, syx: Path, pgo: bool | None = None) -> Path:
    """The `digi-emud` for the device's generated core (built when stale; the build holds benchlock).

    The profile-guided build (`wb pgo build --target daemon`) is used when it exists (PGO None); DIGI_PK_PGO=0 or `pgo=False`
    picks the plain build. DIGI_EMUD_<DEV> / DIGI_EMUD name a binary outright."""
    override = os.environ.get(f"DIGI_EMUD_{device.upper()}") or os.environ.get(
        "DIGI_EMUD"
    )
    if override:
        return Path(override)
    if pgo is None:
        pgo = os.environ.get("DIGI_PK_PGO") != "0"
    if pgo and (device, True) not in _BINARIES:
        try:
            path = _pgo_binary_path(device)
            if path is not None and path.is_file():
                # cargo is a no-op when the sources have not changed since the build
                _BINARIES[(device, True)] = wb_pgo.build_daemon(device)
        except (SystemExit, Exception) as e:  # noqa: BLE001  a PGO problem must not stop a proof
            print(
                f"note: no PGO daemon for {device} ({e}); using the plain build",
                file=sys.stderr,
            )
        if (device, True) not in _BINARIES:
            _BINARIES[(device, True)] = daemon_binary(device, syx, pgo=False)
    if pgo:
        return _BINARIES[(device, True)]
    if (device, False) not in _BINARIES:
        r = subprocess.run(
            [
                sys.executable,
                "-m",
                "tools.emulator.native_emu",
                "--daemon",
                "--build-only",
                str(syx),
            ],
            cwd=ROOT,
            env=python_env(),
            capture_output=True,
            text=True,
        )
        lines = [ln for ln in r.stdout.splitlines() if ln.strip()]
        if r.returncode or not lines or not Path(lines[-1]).is_file():
            raise HarnessError(
                f"cannot build digi-emud for {device}:\n{(r.stderr or r.stdout)[-1500:]}"
            )
        _BINARIES[(device, False)] = Path(lines[-1])
    return _BINARIES[(device, False)]


def daemon_identity(device: str) -> str:
    """A short key of the `digi-emud` file and the SHARC core library a run for DEVICE would use ('' when the binary does not
    exist yet): a kept daemon is reused only under the same key, so a daemon of another binary or another core (another
    session's, or one from before an edit) is never reloaded. It reads file metadata only and never builds."""
    override = os.environ.get(f"DIGI_EMUD_{device.upper()}") or os.environ.get(
        "DIGI_EMUD"
    )
    exe = (
        Path(override)
        if override
        else _BINARIES.get((device, True))
        or _BINARIES.get((device, False))
        or _pgo_binary_path(device)
    )
    parts = [_file_identity(exe)]
    if not parts[0]:
        return ""
    parts.append(_file_identity(_core_library(device)))
    return hashlib.sha256("|".join(parts).encode()).hexdigest()[:8]


_PGO_PATHS: dict[str, Path | None] = {}


def _pgo_binary_path(device: str) -> Path | None:
    if device not in _PGO_PATHS:
        _PGO_PATHS[device] = wb_pgo.daemon_path(device)
    return _PGO_PATHS[device]


def _core_library(device: str) -> Path | None:
    """The core library the run loads: `DIGI_SHARC_CORE_LIB_<DEV>`, else the stored library of the current inputs."""
    named = os.environ.get(f"DIGI_SHARC_CORE_LIB_{device.upper()}")
    if named:
        return Path(named)
    from tools.devtools import core_store

    return core_store.restored_library(device)


def _file_identity(path: Path | None) -> str:
    try:
        st = path.stat() if path is not None else None
    except OSError:
        st = None
    if st is None or path is None:
        return ""
    return f"{path.resolve()}:{st.st_size}:{st.st_mtime_ns}"


def patched_image(cell: Cell, syx: Path, dest: Path | None = None) -> Path:
    """The stock .syx, or the patch of the cell's modules (out/patch/pk-*.syx; DEST is a private directory for
    processes that run side by side, so none reads an image another is writing)."""
    if not cell.modules:
        return syx
    out = (dest or ROOT / "out" / "patch") / f"pk-{cell.slug}.syx"
    out.parent.mkdir(parents=True, exist_ok=True)
    r = subprocess.run(
        [
            sys.executable,
            "-m",
            "tools.patchkit.patchkit",
            "patch",
            "--firmware",
            str(syx),
            "--modules",
            ",".join(cell.modules),
            "-o",
            str(out),
        ],
        cwd=ROOT,
        env=python_env(),
        capture_output=True,
        text=True,
    )
    if r.returncode:
        raise HarnessError(
            f"patch failed for {cell.name}:\n{(r.stderr or r.stdout)[-1500:]}"
        )
    return out


def temp_run_dir(name: str) -> Path:
    """A fresh run directory in the system temp dir; `finish_run_dir` removes it after a clean run."""
    return Path(tempfile.mkdtemp(prefix=f"pk-run-{name}-"))


def finish_run_dir(run_dir: Path, ok: bool) -> None:
    """Remove a temporary run dir after a clean run; keep it (and say so) after a failure. Symlinked caches stay."""
    if ok:
        shutil.rmtree(run_dir, ignore_errors=True)
    else:
        print(f"run dir kept: {run_dir}", file=sys.stderr)


@contextlib.contextmanager
def run_dir_scope(
    name: str, explicit: str | Path | None = None, cache_dir: Path = SHARED_CACHE
) -> Iterator[Path]:
    """The run dir of one daemon: EXPLICIT (kept), else a temp dir linked to CACHE_DIR, removed after a clean exit."""
    if explicit:
        yield Path(explicit)
        return
    run_dir = temp_run_dir(name)
    link_shared(run_dir, cache_dir)
    ok = False
    try:
        yield run_dir
        ok = True
    finally:
        finish_run_dir(run_dir, ok)


# Cap of the patched boot-pair cache in GB; env DIGI_PATCHED_CACHE_MAX_GB.
PATCHED_CACHE_MAX_GB = "30"


PATCHED_CACHE_GRACE_S = 2 * 3600  # an entry written in this time is never removed


_patched_pruned: set[Path] = set()


def prune_patched_cache(
    shared: Path,
    max_bytes: int | None = None,
    grace_s: float = PATCHED_CACHE_GRACE_S,
    now: float | None = None,
) -> int:
    """Remove the oldest entries of `shared` (the patched boot-pair cache) until its size is <= max_bytes
    (default `DIGI_PATCHED_CACHE_MAX_GB`, 30 GB). An entry's age is the newest mtime of the entry or its files, so it
    is the time of its last write: the harness cannot tell which entry the daemon restored. Entries newer than
    `grace_s` stay even when the cache is over the cap, so concurrent runs and lanes are safe. Entries that
    vanish during the scan or the removal are ignored. Returns the number of entries removed."""
    if max_bytes is None:
        max_bytes = size_cap.cap_bytes(
            "DIGI_PATCHED_CACHE_MAX_GB", float(PATCHED_CACHE_MAX_GB)
        )
    return len(
        size_cap.evict(
            shared,
            max_bytes,
            grace_s=grace_s,
            now=now,
            apparent=True,  # the entries' file sizes, as before the move onto size_cap
            flat=True,  # one level, stat, no own size, dot entries: as before the move
        )
    )


def link_shared(run_dir: Path, cache_dir: Path) -> None:
    """Make RUN_DIR/patched and RUN_DIR/cards the shared `cache_dir/patched` and `cache_dir/cards-store`. The daemon
    caches the coupled cold boot of a patched MAIN under `patched` (a pair of snapshots keyed by the MAIN, the DSP
    inputs and the card path), so every daemon of a proof run restores it (0.3 s) instead of booting cold (13 s);
    `cards` holds the sample card built from the sample folder (about 15 s) and its ready state, content-keyed.
    The first call of a process caps `patched` (`prune_patched_cache`)."""
    run_dir.mkdir(parents=True, exist_ok=True)
    for name, shared_name in (("patched", "patched"), ("cards", "cards-store")):
        shared = cache_dir / shared_name
        shared.mkdir(parents=True, exist_ok=True)
        if name == "patched" and shared not in _patched_pruned:
            _patched_pruned.add(shared)  # once per process
            prune_patched_cache(shared)
            pid_dirs.sweep(cache_dir / "images")
        link = run_dir / name
        if link.is_symlink() and link.resolve() == shared.resolve():
            continue
        if link.is_symlink() or link.is_file():
            link.unlink()
        elif link.is_dir():  # an older private cache: keep it aside
            link.rename(run_dir / f"{name}.private-{int(time.time())}")
        link.symlink_to(shared.resolve())


SYSTEM_PACKAGE_FILE = ROOT / "dist" / "syspkg" / "runtime" / "system.dksp"


SYSTEM_PACKAGE_STORE_PATH = "digikit/system.dksp"


def install_system_package(folder: Path) -> None:
    """Put the system package on the card folder, where the TS card builder puts it
    (tests/regression/runtime/system-package.ts): `digikit/` of the card holds the store, and stage 1 reads the
    store path `digikit/system.dksp`. Without it every cell boots core-only. Built by `core/runtime:package`."""
    if not SYSTEM_PACKAGE_FILE.exists():
        raise HarnessError(
            f"missing {SYSTEM_PACKAGE_FILE}: run nx run core/runtime:package"
        )
    to = folder / "digikit" / SYSTEM_PACKAGE_STORE_PATH
    to.parent.mkdir(parents=True, exist_ok=True)
    # a temp file in the same folder, renamed into place: a concurrent reader never sees a partial file
    tmp = to.with_name(f".{to.name}.{os.getpid()}.tmp")
    try:
        shutil.copyfile(SYSTEM_PACKAGE_FILE, tmp)
        os.replace(tmp, to)
    finally:
        tmp.unlink(missing_ok=True)


PLUSDRIVE = ROOT / "dist" / "plusdrive" / "plusdrive"


def build_package_card(folder: Path, device: str) -> str:
    """The card image of FOLDER (`plusdrive build`, no project seeded: the same call as the TS card builder's), next to it."""
    if not PLUSDRIVE.exists():
        raise HarnessError(f"missing {PLUSDRIVE}: run nx run plusdrive-format:cli")
    package = (folder / "digikit" / SYSTEM_PACKAGE_STORE_PATH).read_bytes()
    if not package:
        raise HarnessError(f"{folder}: the system package to put on the card is empty")
    key = hashlib.sha256(package).hexdigest()[:12]
    image = (
        folder.parent / f"{folder.name}-{key}.img"
    )  # content-keyed: one build per package, callers hold the card lock
    if image.exists():
        return str(image)
    tmp = image.with_name(f".{image.name}.{os.getpid()}.tmp")
    try:
        r = subprocess.run(
            [PLUSDRIVE, "build", folder, "-o", tmp, "--device", device, "--no-project"],
            cwd=ROOT, capture_output=True, text=True, timeout=120,
        )  # fmt: skip
        if r.returncode:
            raise HarnessError(f"plusdrive build: {r.stderr}{r.stdout}")
        stored = subprocess.run(
            [PLUSDRIVE, "store", "ls", tmp, "--device", device, "--cat", f"digikit/{SYSTEM_PACKAGE_STORE_PATH}"],
            cwd=ROOT, capture_output=True, timeout=120,
        )  # fmt: skip
        why = package_mismatch(
            package, stored.stdout if stored.returncode == 0 else b""
        )
        if why:
            raise HarnessError(f"{image}: not stored, {why}")
        os.replace(tmp, image)
    finally:
        tmp.unlink(missing_ok=True)
    return str(image)


def package_mismatch(want: bytes, stored: bytes) -> str | None:
    """Why the package in a built card is not the package its key was computed from (size and sha256), or None.
    The image is stored under that key only when this is None."""
    if (
        len(stored) == len(want)
        and hashlib.sha256(stored).digest() == hashlib.sha256(want).digest()
    ):
        return None
    return (
        f"the package in the card is {len(stored)} bytes (sha256 {hashlib.sha256(stored).hexdigest()[:12]}), "
        f"the key's package {len(want)} bytes (sha256 {hashlib.sha256(want).hexdigest()[:12]})"
    )


def canonical_card(cache_dir: Path, card: str) -> str:
    """The card path the pair key hashes is the card file's path: give every daemon the same path (a symlink in
    CACHE_DIR to the first daemon's image; the card is read-only, the guest's writes live in an overlay)."""
    d = cache_dir / "cards"
    d.mkdir(parents=True, exist_ok=True)
    real = Path(card)
    link = d / (real.parent.name + "-" + real.name)
    for _ in range(3):
        if (
            link.is_symlink() and not link.exists()
        ):  # the first daemon's run dir is gone
            link.unlink(missing_ok=True)
        if not link.is_symlink():
            tmp = d / f".{link.name}.{os.getpid()}"
            tmp.unlink(missing_ok=True)
            tmp.symlink_to(real.resolve())
            os.replace(
                tmp, link
            )  # atomic: concurrent first daemons both end with a valid link
        if link.exists():
            return str(link)
    return card


@contextlib.contextmanager
def boot_lock(cache_dir: Path | None, image: Path) -> Iterator[None]:
    """One process at a time loads a given image: the first boots cold and caches the pair, the others wait and
    restore it. Without a cache dir: no lock."""
    if cache_dir is None:
        yield
        return
    import fcntl

    lock_dir = cache_dir / "locks"
    lock_dir.mkdir(parents=True, exist_ok=True)
    with (lock_dir / f"{image.name}.lock").open("w") as f:
        fcntl.flock(f, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(f, fcntl.LOCK_UN)


def oled_pixel(frame: bytes, x: int, y: int) -> int:
    """Pixel (x, y) of a raw 128x64 OLED frame: byte (7 - y / 8) + 8 x, bit y % 8 (`digi_client.oled_png`)."""
    return frame[(7 - y // 8) + 8 * x] >> (y % 8) & 1


def frame_diff(
    got: bytes, want: bytes
) -> tuple[int, tuple[int, int, int, int] | None, bytes]:
    """(pixels that differ, their bounding box (x0, y0, x1, y1) inclusive in OLED pixels, a raw frame with just those pixels set)."""
    changed = bytearray(len(got))
    n = 0
    box: list[int] | None = None
    for x in range(128):
        for y in range(64):
            if oled_pixel(got, x, y) != oled_pixel(want, x, y):
                changed[(7 - y // 8) + 8 * x] |= 1 << (y % 8)
                n += 1
                box = (
                    [x, y, x, y]
                    if box is None
                    else [
                        min(box[0], x),
                        min(box[1], y),
                        max(box[2], x),
                        max(box[3], y),
                    ]
                )
    return n, (tuple(box) if box else None), bytes(changed)  # type: ignore[return-value]


def _frame_file(cell: str, segment: str, name: str, digest: str) -> Path:
    return SMOKE_FRAMES / cell / segment.replace("/", "_") / f"{name}.{digest}.oled"


def remember_frame(cell: str, segment: str, name: str, digest: str, raw: bytes) -> None:
    """Keep RAW as the frame of the golden DIGEST (the last one that matched or was recorded; an older frame of the same checkpoint goes)."""
    path = _frame_file(cell, segment, name, digest)
    path.parent.mkdir(parents=True, exist_ok=True)
    for old in path.parent.glob(f"{name}.*.oled"):
        if old != path:
            old.unlink(missing_ok=True)
    path.write_bytes(raw)


def explain_mismatch(
    cell: str,
    segment: str,
    name: str,
    got: bytes,
    got_digest: str,
    want_digest: str,
    out_dir: Path,
) -> tuple[str, dict[str, Any]]:
    """The detail text and the record of a frame that is not the golden: got.png always; want.png and diff.png and the changed box
    and pixel count when the frame of the golden is in the local cache (`remember_frame`)."""
    from tools.control.digi_client import oled_png

    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "got.png").write_bytes(oled_png(got))
    head = f"got {got_digest[:8]} want {want_digest[:8]}"
    cached = _frame_file(cell, segment, name, want_digest)
    if not cached.exists():
        return (
            f"{head}; no local frame for the golden (run once on main to fill the cache); got.png in {out_dir}",
            {"frames": str(out_dir), "want_cached": False},
        )
    want = cached.read_bytes()
    n, box, changed = frame_diff(got, want)
    (out_dir / "want.png").write_bytes(oled_png(want))
    (out_dir / "diff.png").write_bytes(oled_png(changed))
    where = f"x {box[0]}..{box[2]}, y {box[1]}..{box[3]}" if box else "nowhere"
    return (
        f"{n} px differ in {where} (OLED pixels; the PNGs are 4x) ({head}); frames: {out_dir}",
        {"frames": str(out_dir), "want_cached": True, "px": n, "box": box},
    )


def plan_symbol(plan: dict[str, Any], name: str, module: str | None = None) -> int:
    """The address of a module symbol in the symbols of a patch plan: the exact name or, for a Rust static, the end of
    its mangled name (`..._15pk_digikit_menu5STORE`). MODULE (a module id) limits the search to that module's symbols."""
    found = {
        v
        for k, v in plan["symbols"].items()
        if (module is None or k.startswith(f"{module}@"))
        and (k.endswith(":" + name) or re.search(r"\d%s$" % re.escape(name), k))
    }
    if len(found) != 1:
        raise HarnessError(
            f"symbol {name} ({module or 'any module'}): {len(found)} addresses in the plan"
        )
    return found.pop()


def runtime_text() -> str:
    """The runtime version as the menu prints it (`major.minor.patch` of the packed value generated from sdk/sdk.toml)."""
    from tools.device.dklog_kinds import RUNTIME_PACKED as v

    return f"{v >> 16}.{v >> 8 & 255}.{v & 255}"


def text_rows(
    word: Callable[[int], int], base: int, count: int, stride: int
) -> list[str]:
    """COUNT NUL-terminated rows of STRIDE bytes at BASE, read by big-endian words (WORD(addr))."""
    rows = []
    for i in range(count):
        raw = b"".join(
            word(base + stride * i + 4 * k).to_bytes(4, "big")
            for k in range(stride // 4)
        )
        rows.append(raw.split(b"\0")[0].decode("latin-1"))
    return rows


def missing_rows(rows: list[str], has: list[str]) -> list[str]:
    """The strings of HAS (`{runtime}` expanded) that no row equals."""
    want = [h.replace("{runtime}", runtime_text()) for h in has]
    return [w for w in want if w not in rows]


class Goldens:
    """Frame hashes (sha256 hex of the 1024 raw OLED bytes) keyed `DEV-FW/modset/segment/checkpoint`."""

    def __init__(self, path: Path = GOLDENS):
        self.path = path
        self.data: dict[str, str] = self._read()
        self.changes: dict[str, str] = {}
        self.dirty = False

    def _read(self) -> dict[str, str]:
        try:
            return json.loads(self.path.read_text())
        except (OSError, ValueError):
            return {}

    def get(self, key: str) -> str | None:
        return self.data.get(key)

    def set(self, key: str, value: str) -> None:
        if self.data.get(key) != value:
            self.data[key] = value
            self.changes[key] = value
            self.dirty = True

    def save(self) -> None:
        """Write our changes into the file as it is now (cells recorded by other processes meanwhile are kept)."""
        if not self.dirty:
            return
        import fcntl

        self.path.parent.mkdir(parents=True, exist_ok=True)
        OUT.mkdir(parents=True, exist_ok=True)
        with (OUT / "goldens.lock").open("w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            merged = self._read()
            merged.update(self.changes)
            tmp = self.path.with_suffix(f".tmp{os.getpid()}")
            tmp.write_text(json.dumps(merged, indent=1, sort_keys=True) + "\n")
            os.replace(tmp, self.path)
        self.data = merged
        self.changes.clear()
        self.dirty = False


@dataclass
class Check:
    name: str
    ok: bool
    detail: str = ""


class Failure(Exception):
    """The firmware misbehaved (fault, halt, stall): the segment stops."""


class Session:
    """One daemon on one cell: spawn, load the image, run segments from `restart`."""

    def __init__(
        self,
        cell: Cell,
        goldens: Goldens,
        update: bool = False,
        log: Path | None = None,
        run_name: str | None = None,
        env: dict[str, str] | None = None,
        cache_dir: Path | None = None,
        run_dir: Path | None = None,
        dsp: str = "sharc",
    ):
        self.dsp = dsp
        self.cell, self.goldens, self.update = cell, goldens, update
        self.run_dir = run_dir  # explicit: kept; None: a temp dir made by open, removed after a clean close
        self.env = dict(env or {})
        self.cache_dir = cache_dir  # shared by the processes of one proof run: patched-boot pairs and the card
        self.syx, self.ready = firmware_inputs(cell)
        self.log_path = log
        self.run_name = run_name or cell.slug
        self._temp_run_dir = False
        self.emu: Emu | None = None
        self.events: list[dict[str, Any]] = []
        self.checks: list[Check] = []
        self.segment = ""
        self.pcm_mark = 0
        self.frames: dict[str, str] = {}
        self.load_report: dict[str, Any] = {}
        # wall seconds by kind (spawn_s, load_s, reset_s, run_s) and the emulated milliseconds run (emu_ms)
        self.timings: dict[str, float] = {}
        self.card: str | None = None
        self.card_override: str | None = (
            None  # a card image file used instead of the sample card (dk:dev --store)
        )
        self.image: Path | None = None

    # -- lifecycle
    def log(self, **entry: Any) -> None:
        if self.log_path is not None:
            with self.log_path.open("a") as f:
                f.write(
                    json.dumps({"t": round(time.time(), 3), **entry}, default=str)
                    + "\n"
                )

    def open(self, image: Path | None = None) -> None:
        cell = self.cell
        started = time.monotonic()
        exe = daemon_binary(cell.device, self.syx)
        if self.run_dir is None:
            self.run_dir = temp_run_dir(self.run_name)
            self._temp_run_dir = True
            if self.cache_dir is None:  # the boot caches must outlive the run dir
                self.cache_dir = SHARED_CACHE
        run_dir = self.run_dir
        if self.cache_dir is not None:
            link_shared(run_dir, self.cache_dir)
        spawn = Emu.spawn_zero if self.dsp == "zero" else Emu.spawn_coupled
        self.emu = spawn(
            self.syx,
            self.ready,
            timeout=300,
            binary=exe,
            run_dir=run_dir,
            env=self.env,
        )
        emu = self.emu
        if self.dsp == "sharc" and emu.status().get("audio") is None:
            raise HarnessError("this digi-emud has no coupled audio")
        emu.subscribe()
        if self.card_override:
            self.card = self.card_override
        else:
            # every cell has a card: the sample card of a device that has one (the daemon seeds a project into it), else a
            # card of the package alone, built by the plusdrive CLI like the TS card builder does
            sample = (
                pk_device.load(cell.device).get("acceptance", {}).get("sample_card")
            )
            folder = OUT / ("samples" if sample else f"card-package-{cell.device}")
            if sample:
                card_check.make_samples(folder)
            install_system_package(folder)
            with boot_lock(self.cache_dir, Path(f"card-{self.cell.device}")):
                if sample:
                    self.card = emu.call("card.load", dir=str(folder))["card"]
                else:
                    self.card = build_package_card(folder, cell.device)
            if self.cache_dir is not None:
                self.card = canonical_card(self.cache_dir, self.card)
        self.timings["spawn_s"] = time.monotonic() - started
        private = (
            self.cache_dir / "images" / str(os.getpid())
            if self.cache_dir is not None
            else None
        )
        self.load(image or patched_image(cell, self.syx, private))

    def load(self, image: Path, settle: bool = False) -> dict[str, Any]:
        """`firmware.load` the image (hot DSP, or the cached coupled cold boot); LoadFailure when it does not
        come up. Segments start from `restart` themselves; SETTLE does one here too."""
        emu = self.emu
        assert emu is not None
        started = time.monotonic()
        params: dict[str, Any] = {
            "syx": str(image),
            "force": True,
            "auto_no": True,
            "start": "auto",
        }
        if self.card:
            params["card"] = self.card
        try:
            with boot_lock(self.cache_dir, image):
                report = emu.call("firmware.load", **params)
        except EmuError as e:
            raise LoadFailure(f"firmware.load {image.name}: {e}") from e
        self.image = image
        self.load_report = report
        self.timings["load_s"] = time.monotonic() - started
        emu.watchdog(self.cell.stall_ms)
        if settle:
            self.reset()
        return report

    def close(self, ok: bool = True) -> None:
        if self.emu is not None:
            try:
                self.emu.__exit__(None, None, None)
            finally:
                self.emu = None
        if self._temp_run_dir and self.run_dir is not None:
            finish_run_dir(self.run_dir, ok)
            self._temp_run_dir = False

    def __enter__(self) -> Session:
        return self

    def __exit__(self, exc_type: object, *exc: object) -> None:
        self.close(ok=exc_type is None)

    # -- state and health
    def reset(self) -> None:
        """Back to the ready state, modal closed, PCM tap fresh: the start of every segment."""
        emu = self.emu
        assert emu is not None
        started = time.monotonic()
        emu.restart(auto_no=True)
        self.timings["reset_s"] = self.timings.get("reset_s", 0.0) + (
            time.monotonic() - started
        )
        emu.drain_events()
        self.run_ms(300)
        if self.dsp == "sharc":
            emu.pcm_start()
        self.pcm_mark = 0
        self.health("ready")
        status = emu.status()
        cf = status["cf"]
        ok = bool(cf["ready"]) and cf["phase"] == "ready" and cf["main_ui_reached"]
        ok = ok and cf.get("filesystem_verified") is not False
        self.check(
            "ready contract",
            ok,
            f"phase={cf['phase']} main_ui={cf['main_ui_reached']} fs={cf.get('filesystem_verified')}",
        )

    @property
    def ms(self) -> int:
        """ColdFire instructions per emulated millisecond on this cell's device."""
        return pk_device.instructions_per_ms(self.cell.device)

    def key(self, name: str | int) -> int:
        """The wire code of a panel key of this cell's device."""
        try:
            return pk_device.panel_key(self.cell.device, name)
        except KeyError:
            raise HarnessError(
                f"unknown panel key {name!r} on {self.cell.device}"
            ) from None

    def encoder(self, name: str | int) -> int:
        """The encoder code of a named encoder of this cell's device."""
        try:
            return pk_device.encoder_code(self.cell.device, name)
        except KeyError:
            raise HarnessError(
                f"unknown encoder {name!r} on {self.cell.device}"
            ) from None

    def run_ms(self, ms: float) -> None:
        emu = self.emu
        assert emu is not None
        n = int(ms * self.ms)
        self.timings["emu_ms"] = self.timings.get("emu_ms", 0.0) + ms
        started = time.monotonic()
        try:
            while n > 0:
                chunk = min(n, 200_000_000)
                try:
                    emu.step(chunk, timeout_wall_s=300)
                except EmuError as e:
                    if e.code == 6:
                        self.events.extend(emu.drain_events())
                        raise Failure(f"fault: {e}") from e
                    raise
                n -= chunk
        finally:
            self.timings["run_s"] = self.timings.get("run_s", 0.0) + (
                time.monotonic() - started
            )

    def health(self, where: str) -> None:
        """Fault, DSP halt and stall now? Raises Failure (the segment stops)."""
        emu = self.emu
        assert emu is not None
        status = emu.status()
        self.events.extend(e for e in emu.drain_events() if e["kind"] != "frame")
        cf, audio, beat = status["cf"], status.get("audio") or {}, status["heartbeat"]
        if cf.get("error") or cf["phase"] == "fault":
            raise Failure(f"fault at {where}: {cf.get('error')} pc={cf['pc']:#x}")
        if audio.get("halted"):
            raise Failure(f"DSP halt at {where}: {audio['halted']}")
        if beat["stalled"] or beat["stall_count"]:
            raise Failure(
                f"stall at {where}: mainloop_hits={beat['mainloop_hits']} stall_count={beat['stall_count']} "
                f"(threshold {beat['stall_ms']} ms)"
            )
        if any(e["kind"] == "lagged" for e in self.events):
            raise Failure(f"event queue lagged at {where}")

    def wait_event(self, kind: str, timeout_s: float = 3.0) -> bool:
        """Events are written by a socket thread and can follow their reply: poll `status` until one of KIND is
        in `events` (True) or TIMEOUT_S passes."""
        emu = self.emu
        assert emu is not None
        end = time.monotonic() + timeout_s
        while time.monotonic() < end:
            if any(e["kind"] == kind for e in self.events):
                return True
            emu.status()
            self.events.extend(e for e in emu.drain_events() if e["kind"] != "frame")
            time.sleep(0.05)
        return any(e["kind"] == kind for e in self.events)

    def check(self, name: str, ok: bool, detail: str = "", **extra: Any) -> None:
        self.checks.append(
            Check(f"{self.segment}/{name}" if self.segment else name, ok, detail)
        )
        self.log(check=name, segment=self.segment, ok=ok, detail=detail, **extra)

    # -- actions
    def mark_pcm(self) -> None:
        if self.dsp == "zero":
            return
        emu = self.emu
        assert emu is not None
        self.pcm_mark = len(emu.pcm_report().get("window_rms") or [])

    def do_tap(self, keys: str | int | list[Any], hold_ms: float = 20) -> None:
        emu = self.emu
        assert emu is not None
        self.mark_pcm()
        seq = keys if isinstance(keys, list) else [keys]
        held = [self.key(k) for k in seq[:-1]]
        for code in held:
            emu.button(code, True)
            self.run_ms(5)
        emu.tap(self.key(seq[-1]), hold=int(hold_ms * self.ms))
        self.run_ms(hold_ms + 5)
        for code in reversed(held):
            emu.button(code, False)
            self.run_ms(5)
        self.health(f"tap {keys}")

    def do_hold(self, key: str | int, ms: float) -> None:
        emu = self.emu
        assert emu is not None
        self.mark_pcm()
        code = self.key(key)
        emu.button(code, True)
        self.run_ms(ms)
        emu.button(code, False)
        self.run_ms(5)
        self.health(f"hold {key}")

    def do_turn(self, enc: str | int, by: int) -> None:
        emu = self.emu
        assert emu is not None
        self.mark_pcm()
        emu.turn(self.encoder(enc), by)
        self.run_ms(10)
        self.health(f"turn {enc} {by}")

    # -- parameter read-back and knob helpers (DT2: finding 02, "A machine is eight fixed engine slots")
    SOUND_PTRS = 0x8000470C  # 16 pointers to the tracks' Sound objects; the parameter array is at +0x14
    TX_FRAME = 0x80005348  # the ColdFire -> DSP frame; machine parameter words at 0xda + 0x60 * track + 2 * (idx - 25)

    def _u16(self, addr: int) -> int:
        assert self.emu is not None
        word = self.emu.peek32(addr & ~3) or 0
        return ((word >> 16) if addr % 4 == 0 else word) & 0xFFFF

    def mirror(self, idx: int, track: int = 0) -> int:
        """The s16 of parameter slot IDX (25..34: the machine's engine slots) of TRACK's Sound object, as unsigned."""
        assert self.emu is not None
        sound = self.emu.peek32(self.SOUND_PTRS + 4 * track) or 0
        return self._u16(sound + 0x14 + 2 * idx)

    def tx_word(self, idx: int, track: int = 0) -> int:
        """The word of engine slot IDX in the TX frame the DSP reads (valid after the next frame that follows a change)."""
        return self._u16(self.TX_FRAME + 0xDA + 0x60 * track + 2 * (idx - 25))

    def turn_burst(
        self, enc: str | int, detents: int, events: int, gap_ms: float = 2
    ) -> None:
        """EVENTS encoder events of DETENTS each, GAP_MS apart. The encoder accelerates by the time between events and
        a value moves about one raw step per slow event (finding 03): a slow single event can change nothing."""
        emu = self.emu
        assert emu is not None
        self.mark_pcm()
        for _ in range(events):
            emu.turn(self.encoder(enc), detents)
            self.run_ms(gap_ms)
        self.run_ms(100)
        self.health(f"burst {enc} {detents}x{events}")

    def turn_to(
        self,
        enc: str | int,
        idx: int,
        target: int,
        tol: int = 0x300,
        track: int = 0,
        rounds: int = 80,
    ) -> int:
        """Turn ENC until slot IDX reads within TOL of TARGET (bursts of 3 events, sign by the error); returns the
        value reached. Raises Failure when ROUNDS bursts do not get there."""
        for _ in range(rounds):
            v = self.mirror(idx, track)
            err = target - v
            if abs(err) <= tol:
                return v
            self.turn_burst(enc, 4 if err > 0 else -4, 3 if abs(err) < 0x1000 else 8)
        v = self.mirror(idx, track)
        raise Failure(f"turn_to {enc}: slot {idx} is {v:#x}, wanted {target:#x}")

    def frame(self) -> tuple[str, bytes]:
        assert self.emu is not None
        _, raw = self.emu.frame()
        return hashlib.sha256(raw).hexdigest(), raw

    FRAME_POLL_MS = 50

    def frame_when_reached(self, key: str, within_ms: float) -> tuple[str, bytes]:
        """The frame once the firmware shows the golden of KEY, polled in emulated time every FRAME_POLL_MS for at most
        WITHIN_MS (a guard against a hang, not a delay: the poll ends when the firmware has got there). Without a golden to
        wait for (`--update`, or none recorded) it runs the whole bound and takes the last frame."""
        want = None if self.update else self.goldens.get(key)
        digest, raw = self.frame()
        waited = 0.0
        while digest != want and waited < within_ms:
            self.run_ms(self.FRAME_POLL_MS)
            self.health(f"wait for {key}")
            waited += self.FRAME_POLL_MS
            digest, raw = self.frame()
        self.timings["frame_wait_ms"] = self.timings.get("frame_wait_ms", 0.0) + waited
        return digest, raw

    def expect_frame(
        self, name: str, differs_from: str | None = None, within_ms: float = 0
    ) -> None:
        key = f"{self.cell.golden_prefix}/{self.segment}/{name}"
        digest, raw = self.frame_when_reached(key, within_ms)
        png_dir = OUT / "frames" / self.cell.slug
        png_dir.mkdir(parents=True, exist_ok=True)
        from tools.control.digi_client import oled_png

        (png_dir / f"{self.segment}-{name}.png").write_bytes(oled_png(raw))
        self.frames[f"{self.segment}/{name}"] = digest
        if differs_from is not None:
            other = self.frames.get(f"{self.segment}/{differs_from}")
            self.check(
                f"{name} differs from {differs_from}",
                other is not None and other != digest,
            )
        if self.update:
            self.goldens.set(key, digest)
            remember_frame(self.cell.golden_prefix, self.segment, name, digest, raw)
            self.check(f"frame {name}", True, f"golden recorded {digest[:12]}")
            return
        want = self.goldens.get(key)
        if want is None:
            self.check(
                f"frame {name}", False, f"no golden for {key} (run with --update)"
            )
        elif want == digest:
            remember_frame(self.cell.golden_prefix, self.segment, name, digest, raw)
            self.check(f"frame {name}", True, f"got {digest[:12]} want {want[:12]}")
        else:
            detail, extra = explain_mismatch(
                self.cell.golden_prefix,
                self.segment,
                name,
                raw,
                digest,
                want,
                png_dir / "mismatch" / f"{self.segment.replace('/', '_')}-{name}",
            )
            self.check(f"frame {name}", False, detail, **extra)

    def expect_pcm_db(self, lo: float | None, hi: float | None) -> None:
        emu = self.emu
        assert emu is not None
        windows = (emu.pcm_report().get("window_rms") or [])[self.pcm_mark :]
        peak = max(windows, default=0.0)
        db = 20 * math.log10(peak) if peak > 0 else -math.inf
        ok = (lo is None or db >= lo) and (hi is None or db <= hi)
        self.check(
            "pcm",
            ok,
            f"peak window {db:.1f} dBFS over {len(windows)} windows (want {lo}..{hi})",
        )

    def expect_mem(self, want: dict[str, Any]) -> None:
        emu = self.emu
        assert emu is not None
        label = want.get("symbol")
        addr = self.symbol(label, want.get("module")) if label else int(want["addr"])
        mask = int(want.get("mask", 0xFFFFFFFF))
        got = emu.peek32(addr)
        ok = got is not None and got & mask == int(want["eq"])
        self.check(
            f"mem {label or f'{addr:#x}'}",
            ok,
            f"got {'unmapped' if got is None else f'{got & mask:#x}'} want {int(want['eq']):#x} (mask {mask:#x})",
        )

    def symbol(self, name: str, module: str | None = None) -> int:
        """The address of a symbol of the image's patch plan (`patchkit patch` wrote it next to the image)."""
        plan = self.image.with_suffix(".plan.json") if self.image else None
        if plan is None or not plan.is_file():
            raise HarnessError(f"symbol {name}: the image has no plan")
        return plan_symbol(json.loads(plan.read_text()), name, module)

    def static(self, name: str) -> int:
        """The address of a static a host reads: a host-directory id (`MENU_ABOUT`: a static of the system package, found through
        the resident `DKRT_HOST_DIR`, runtime/core/abi.toml) or else a symbol of the patch plan."""
        if name not in pk_hostdir.ids():
            return self.symbol(name)
        emu = self.emu
        assert emu is not None
        return pk_hostdir.read_package_address(
            lambda a: emu.peek32(a) or 0, self.symbol("DKRT_HOST_DIR"), name
        )

    def expect_text(self, want: dict[str, Any]) -> None:
        emu = self.emu
        assert emu is not None
        base = self.static(want["rows"])
        count = emu.peek32(self.static(want["count"])) or 0
        rows = text_rows(
            lambda a: emu.peek32(a) or 0, base, count, int(want.get("stride", 24))
        )
        lost = missing_rows(rows, list(want["has"]))
        self.check(
            f"text {want['rows']}",
            not lost,
            f"rows {rows}" if not lost else f"no row {lost} in {rows}",
        )

    def expect_dsp(self, want: dict[str, Any]) -> None:
        emu = self.emu
        assert emu is not None
        raw = bytes.fromhex(want["hex"])
        got = emu.dsp_peek(int(want["addr"]), len(raw))["hex"]
        self.check(
            f"dsp {int(want['addr']):#x}",
            got == raw.hex(),
            f"got {got} want {raw.hex()}",
        )

    def stress(self, seed: int, actions: int) -> None:
        rng = random.Random(seed)
        keys = (
            [c for c in range(1, 25)]
            + [25 + i for i in range(16)]
            + [41 + i for i in range(8)]
        )
        trace = []
        for i in range(actions):
            roll = rng.random()
            if roll < 0.55:
                code = rng.choice(keys)
                trace.append(f"tap {code}")
                self.do_tap(code, hold_ms=rng.choice([10, 20, 40]))
            elif roll < 0.8:
                enc, by = rng.randint(1, 9), rng.choice([-3, -2, -1, 1, 2, 3])
                trace.append(f"turn {enc} {by}")
                self.do_turn(enc, by)
            elif roll < 0.9:
                a, b = rng.choice([16, 17, 23, 22]), rng.choice(keys)
                trace.append(f"chord {a}+{b}")
                self.do_tap([a, b])
            else:
                ms = rng.choice([20, 60, 150])
                trace.append(f"wait {ms}")
                self.run_ms(ms)
            if i % 8 == 7:
                self.health(f"stress step {i} ({trace[-1]})")
        self.log(stress_seed=seed, trace=trace)
        self.check(f"stress {actions} inputs (seed {seed})", True)

    # -- steps
    def run_steps(self, steps: list[dict[str, Any]]) -> None:
        for step in steps:
            devices = step.get("device")
            if devices and self.cell.device not in (
                devices if isinstance(devices, list) else [devices]
            ):
                continue
            self.log(step=step)
            if "tap" in step:
                self.do_tap(step["tap"], step.get("hold_ms", 20))
            elif "hold" in step:
                self.do_hold(step["hold"], step.get("ms", 500))
            elif "turn" in step:
                if (
                    "events" in step
                ):  # a burst: EVENTS events 2 ms apart (one slow event changes nothing)
                    self.turn_burst(
                        step["turn"], step.get("by", 1), int(step["events"])
                    )
                else:
                    self.do_turn(step["turn"], step.get("by", 1))
            elif "wait_ms" in step:
                self.run_ms(step["wait_ms"])
                self.health(f"wait {step['wait_ms']} ms")
            elif "expect_frame" in step:
                self.expect_frame(
                    step["expect_frame"],
                    step.get("differs_from"),
                    step.get("within_ms", 0),
                )
            elif "expect_pcm_db" in step:
                want = step["expect_pcm_db"]
                self.expect_pcm_db(want.get("min"), want.get("max"))
            elif "expect_mem" in step:
                self.expect_mem(step["expect_mem"])
            elif "expect_text" in step:
                self.expect_text(step["expect_text"])
            elif "expect_dsp" in step:
                self.expect_dsp(step["expect_dsp"])
            elif "expect_no_fault" in step:
                self.health("expect_no_fault")
                self.check("no fault/halt/stall", True)
            elif (
                "_call" in step
            ):  # tests only: a callable(session) that breaks or inspects the guest
                step["_call"](self)
            elif "stress" in step:
                s = step["stress"]
                self.stress(int(s.get("seed", 1)), int(s.get("actions", 40)))
            else:
                raise HarnessError(f"step without an action: {step}")

    def measure_dsp(
        self, window_ms: int = 1000, parts: int = 10
    ) -> tuple[float, float]:
        """(mean, max over PARTS sub-windows) of the DSP busy instructions per block with TRIG 1 held (the default
        voice), after the same settling as every segment. Counters: status.audio.dsp_tiers (idle skip excluded)."""
        emu = self.emu
        assert emu is not None

        def tiers() -> dict[str, Any]:
            return (emu.status().get("audio") or {}).get("dsp_tiers") or {}

        self.reset()
        self.run_ms(1500)
        emu.button(self.key("TRIG 1"), True)
        self.run_ms(100)  # the note-on settles
        first = last = tiers()
        worst = 0.0
        for _ in range(parts):
            self.run_ms(window_ms / parts)
            now = tiers()
            part = pk_dsp_budget.busy_per_block(last, now)
            if part is not None:
                worst = max(worst, part)
            last = now
        emu.button(self.key("TRIG 1"), False)
        self.health("dsp budget window")
        mean = pk_dsp_budget.busy_per_block(first, last)
        if mean is None:
            raise HarnessError(
                "no DSP block ran in the budget window (status.audio.dsp_tiers)"
            )
        return mean, worst

    def run_segment(self, name: str, steps: list[dict[str, Any]]) -> bool:
        """One segment from a fresh `restart`; True when every check passed."""
        self.segment = name
        before = len(self.checks)
        started = time.monotonic()
        try:
            self.reset()
            self.run_steps(steps)
            self.health("end")
        except Failure as e:
            self.check("health", False, str(e))
            self.log(failure=str(e), events=self.events[-20:])
        except (EmuError, HarnessError) as e:
            self.check("error", False, str(e))
        self.log(segment=name, seconds=round(time.monotonic() - started, 2))
        self.segment = ""
        return all(c.ok for c in self.checks[before:])
