#!/usr/bin/env python3
"""Profile-guided optimisation for the coupled DN2 native desktop build.

Trained profiles live in one store shared by every worktree of the clone, ``<git common dir>/pgo-profiles/<device>/<host-triple>/``
(see :func:`store_dir`); experiment output (train logs, hash cache, old bench-* and ab-* dirs) stays under ``out/native/pgo/<device>/<host-triple>/``
of the worktree (ignored by git). The store holds:

    manifest.json          what the profile of the last main-tree training was trained from
    by-key/<key>.json      the same record per profile key; every training writes one, and a
                           lane's training writes only this (``train --set-current`` also
                           overwrites manifest.json). Readers use the by-key file of the
                           tree's current key when there is one (status ok), else manifest.json.
    profiles/<sha>.profdata  merged profile, content addressed
    current.profdata       link to the newest profile

The worktree state holds the train logs, the hash cache and old experiment dirs that ``clean`` removes.

The hosts (app, ``coupled-run``, ``digi-emud``) hold no generated core: the DSP hot loop (the generated blocks and
interpreter of a device) runs in the core library that the host loads from the store. Training covers both: every
``train`` builds the host AND the core library of each device it runs instrumented (``-Cprofile-generate``, the library
through ``core_store.build_plan(instrument=...)``), runs the workload with ``DIGI_SHARC_CORE_LIB_<DEV>`` naming the
instrumented libraries, and merges the ``.profraw`` files of the host and the libraries into one profile per training
target (the libraries write theirs through the same ``LLVM_PROFILE_FILE``, into ``state/raw-<pid>``, removed after the
merge). The ``-Cprofile-generate`` directory in the flags is fixed per target dir, so cargo keeps its builds between
trainings (`mise run perf:pgo` trains dn2, dt2, then both). An instrumented library is built once per key in the lane and kept in the store
``<git common dir>/sharc-core-pgo-instrument`` (the key holds no lane path), so every training and every lane restores it.
``train`` skips a device whose profile for the current key exists (``--force`` trains again; a workload edit that keeps
the workload name needs ``--force``). Every manifest has ``phase_seconds``. The
profile is used twice: ``-Cprofile-use`` for the host (the launcher's ``pgo-use`` build) and for the library of each
device it covers (``profile_devices``: ``dn2`` the DN2 library, ``dt2`` the DT2 one, ``both`` both). A profile-guided
library is a store entry whose key holds the profile content (``core_store.build_plan(profdata=...)``;
``tools/devtools/verify_build.py cores --pgo``); the launcher (``native_emu.core_library_env``) and ``verify_build
daemons`` give a launch with a fresh profile (status ok or stale) that library and every other launch the plain one. The
header ignores the PGO flags, so PGO and plain hosts and libraries work together; an explicit
``DIGI_SHARC_CORE_LIB_<DEV>`` wins. The generated core is an input of the profile key (a stale core marks the profile
stale) and the library crates are in its package list.

Cargo target dirs come from tools/emulator/native_target.py. Host builds use the no-core dir
(``out/native/target/nogen``): the plain release build in the dir itself (shared with the
other hosts), the profile builds differ by RUSTFLAGS and use ``pgo-instrument/`` and ``pgo-use/`` (``pgo-use-<device>/``
for the DT2 and ``both`` profiles) below it. No host build sets ``SHARC_GEN_DIR``.

Commands: ``train``, ``clean [--dry-run] [--days N]``, ``check``, ``verify``, ``link-current``, ``coupled-build``,
``build`` and ``run`` (a workload test binary of a generated core, used by tools/sharc_dev/sharc_circstats.py). Paired timing
is tools/devtools/coupled_ab.py and sharc_cells.py.

DT2 (``--device dt2`` on ``train``/``check``/``coupled-build``): the desktop app
has no DT2 workload (its gate restores the DN2 ready snapshot), so the profile is
trained on an instrumented ``coupled-run`` (packages/emulator/coupled) on the one-sample
card's ready state (tools/emulator/dt2_sample_check.py): ``dt2-sample-trig`` plus the FX
scenarios of :data:`DT2_WORKLOAD` (bit reduction, delay send, reverb send, master
compressor). State lives in ``out/native/pgo/dt2/<triple>/`` (own manifest and
profiles). The generated core is SHARC_GEN_DIR, else the one registered for the
DT2 DSP image. The profile applies to ``coupled-run`` only; ``coupled-build
--profile PATH|current`` builds it (any profile, e.g. the DN2 one for a
cross-device check) and tools/devtools/coupled_ab.py times it::

    uv run python -m tools.emulator.native_pgo train --device dt2 [--runs 3] [--variant NAME]
    uv run python -m tools.emulator.native_pgo check --device dt2
    uv run python -m tools.emulator.native_pgo coupled-build --device dt2 [--profile PATH|current] [--variant NAME]

DT2 (``--device dt2`` on ``train``/``check``/``coupled-build``): the desktop app
has no DT2 workload (the gate restores the DN2 ready snapshot), so the profile is
trained on an instrumented ``coupled-run`` (packages/emulator/coupled) on the one-sample
card's ready state (tools/emulator/dt2_sample_check.py): ``dt2-sample-trig`` plus the FX
scenarios of :data:`DT2_WORKLOAD` (bit reduction, delay send, reverb send,
master compressor), a few seconds each. Its profile lives in
``<store>/dt2/<triple>/`` (own manifest and profiles). The generated core
is SHARC_GEN_DIR, else the one registered for the DT2 DSP image. The profile
applies to ``coupled-run`` (``coupled-build``, then tools/devtools/coupled_ab.py); the
desktop app's DT2 build is not trained here. ``coupled-build --profile PATH``
applies any profile, e.g. the DN2 one (a cross-device check)::

    uv run python -m tools.emulator.native_pgo train --device dt2 [--runs 3]
    uv run python -m tools.emulator.native_pgo check --device dt2
    uv run python -m tools.emulator.native_pgo coupled-build --device dt2 [--profile PATH] --variant NAME

Two devices (``--device both`` on ``train``/``check``/``verify``/``coupled-build``): the
desktop build runs an engine of each device (it loads both core libraries, ``DIGI_SHARC_CORE_LIB_DN2`` and
``DIGI_SHARC_CORE_LIB_DT2``, from the store) and has its own profile in ``<store>/both/<triple>/``. The DN2
core is ``SHARC_GEN_DIR_DN2``, else ``SHARC_GEN_DIR``, else the one registered for the DN2 DSP image; the DT2 core is
``SHARC_GEN_DIR_DT2``, else the one registered for the DT2 DSP image; they enter the key. The engine is chosen by
the firmware's device at run time. The profile covers the host and both libraries.
Training runs an instrumented ``coupled-run``, one process per workload item:
the DN2 ``exactness-100m`` scenario (the ``coupled_ready_exactness`` workload), the DT2
:data:`DT2_WORKLOAD`, and one runtime replay per device from a fixture directory
(``out/fixtures/runtime/<dev>/``, see :func:`load_fixture`; ``mise run perf:fixture -- --device DEV``
makes it)::

    uv run python -m tools.emulator.native_pgo train --device both [--fixture-dn2 DIR] [--fixture-dt2 DIR]
    uv run python -m tools.emulator.native_pgo check --device both

The training workload is the ``coupled_ready_exactness`` gate, run from the
instrumented desktop APP binary with ``--pgo-train`` (not the test binary:
cargo gives the test target's dependencies other crate hashes than the app's,
so a profile trained on it never matched the app). It needs the private ready fixtures and a generated DSP core (``SHARC_GEN_DIR``).
The launcher (``tools/emulator/native_emu.py``) does not retrain. The policy for every consumer (launchers,
``verify_build cores/daemons --pgo``, ``pk_emud_pgo``, the gate's test builds) is one: a profile whose key matches
is used silently; when the key drifted the newest stored profile of the device is used with one warning that names
the changed components and the retrain command (LLVM drops the data of functions whose code changed, so a slightly
stale profile is safe); a device with PGO and no profile at all is an error with the retrain command. ``DIGI_EMU_PGO=0``
is the one opt-out; a host without PGO (anything but macOS arm64, so CI) and a target without a profile (Syntakt)
build plain without a word. Retrain with ``mise run perf:pgo`` or by launching with DIGI_EMU_PGO_TRAIN=1 (trains a
stale or missing profile first). The key covers the local crates of the binary the profile is trained on and used
by (:func:`binary_graph`: the desktop app for dn2, ``coupled-run`` for dt2 and both; not apps/), and the resolved
name, version, source and features of every crate of that graph; an edit or a dependency bump outside the graph leaves
the profile current. The fast-region lists are read at run time and are not part of the key.

The toolchain must be the rustup 1.98.1 distribution: a Homebrew rustc has the
same version string but different LLVM, and cannot read these profiles.
"""

from __future__ import annotations

import argparse
import contextlib
import dataclasses
import datetime
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import stat
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
from tools.devtools import store, wb_pgo  # noqa: E402
from tools.emulator import digi_env  # noqa: E402

MANIFEST_PATH = "apps/desktop/src-tauri/Cargo.toml"
DEFAULT_GENERATED = digi_env.DEFAULT_GENERATED
READY = digi_env.READY
TOOLCHAIN = digi_env.TOOLCHAIN
TRIPLE = digi_env.TRIPLE
# The features of the PGO use build (tools/emulator/native_emu.py: COUPLED_FEATURES + cf-profile). Training builds the same set
# (the run-time ColdFire profile compiled in, switched off), so the trained profile matches the binary that uses it.
FEATURES = "sharc,play,cf-profile"
BOTH = "both"
COUPLED_MANIFEST = "packages/emulator/coupled/Cargo.toml"
TEST_NAME = "desktop_runtime::coupled::tests::coupled_ready_exactness"
WORKLOAD = "desktop-bin"
EXPECTED_FRAMES = 1139
# The workload is deterministic: one pass gave host instruction counts within 0.03% of four
# on dn2-reset, dn2 and dt2 (sharc_cells, 2026-11-07), so training runs it once.
TRAIN_RUNS = 1
# The workload lists of the trainings (also read by the key of tools/devtools/pgo/key.mjs): (scenario file, scenario names) per device;
# the DN2 half is the `coupled_ready_exactness` workload as a coupled-run scenario. REPLAYS: one runtime replay per device (scenario file,
# scenario, seconds or None for the scenario's own); instrumented runs are 2 to 3 times slower than plain ones: keep them short.
_WORKLOADS = json.loads((ROOT / "tests" / "scenarios" / "pgo-train.json").read_text())
DN2_WORKLOAD: list[tuple[str, list[str]]] = [(f, n) for f, n in _WORKLOADS["dn2"]]
DT2_WORKLOAD: list[tuple[str, list[str]]] = [(f, n) for f, n in _WORKLOADS["dt2"]]
REPLAYS: dict[str, tuple[str, str, float | None]] = {
    device: (f, n, seconds) for device, (f, n, seconds) in _WORKLOADS["replays"].items()
}
SKIP_DIRS = {
    "target",
    "out",
    ".git",
    "node_modules",
}  # `out`: generated output that a test run leaves inside a crate (gitignored)
SKIP_FILES = {
    ".DS_Store"
}  # a file that vanishes is retried in tree_digest, not skipped


def native_target():
    """tools/emulator/native_target.py: cargo target dirs keyed by generated core."""
    from tools.emulator import native_target as module

    return module


def benchlock(mode: str, label: str):
    """Lock for builds (shared) and timed runs (exclusive), see benchlock.py."""
    from tools.devtools import benchlock as module

    return module.hold(mode, label)


def supported_host() -> bool:
    return sys.platform == "darwin" and platform.machine() == "arm64"


def state_dir(triple: str = TRIPLE, device: str = "dn2") -> pathlib.Path:
    return ROOT / "out" / "native" / "pgo" / device / triple


def toolchain_dir() -> pathlib.Path:
    home = pathlib.Path(
        os.environ.get("RUSTUP_HOME") or pathlib.Path.home() / ".rustup"
    )
    return home / "toolchains" / f"{TOOLCHAIN}-{TRIPLE}"


def llvm_profdata() -> pathlib.Path:
    return toolchain_dir() / "lib" / "rustlib" / TRIPLE / "bin" / "llvm-profdata"


def generated_dir(
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> pathlib.Path:
    return digi_env.generated_dir(environ)


NO_CORE = "no generated"  # the start of the error of a missing generated core (not a missing profile)


def device_generated(
    device: str, environ: dict[str, str] | os._Environ[str] | None = None
) -> pathlib.Path:
    """The generated core a profile of DEVICE is keyed with: the one resolution of training, lookup and `coupled-build`
    (a pure lookup: no card build, no ready state).

    dn2: :func:`generated_dir`. both: its DN2 core (:func:`both_generated`, which also takes SHARC_GEN_DIR_DN2 and the
    registered core). dt2: SHARC_GEN_DIR_DT2, else the core registered for the DT2 ready DSP image (the card-ready state
    holds the same image). The launcher's SHARC_GEN_DIR is the DN2 core and never decides for dt2. Raises SystemExit when
    no DT2 core is known."""
    environ = os.environ if environ is None else environ
    if device == BOTH:
        return both_generated(environ)[0]
    if device == "dt2":
        found = second_generated(environ)
        if found is None:
            raise SystemExit(
                f"{NO_CORE} DT2 core registered for the DT2 DSP image "
                "(mise run perf:aot -- dt2 --card-image IMG, or set SHARC_GEN_DIR_DT2)"
            )
        return found
    return generated_dir(environ)


def second_generated(
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> pathlib.Path | None:
    """The DT2 core of the profile of device ``both``: SHARC_GEN_DIR_DT2, else the one registered for the DT2 ready DSP image,
    None when there is none."""
    environ = os.environ if environ is None else environ
    value = environ.get("SHARC_GEN_DIR_DT2")
    if value:
        return pathlib.Path(value)
    return digi_env.gen_for_image(
        digi_env.ready_inputs(environ, device="dt2")["DSP image"]
    )


def both_generated(
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> tuple[pathlib.Path, pathlib.Path]:
    """The cores of the profile of device ``both``: (DN2 core, DT2 core).

    SHARC_GEN_DIR_DN2 (else SHARC_GEN_DIR) and SHARC_GEN_DIR_DT2 name them; without them the
    core registered for each device's ready DSP image is used (DN2: the default
    core), as the launcher finds them (native_emu.other_core).
    """
    environ = os.environ if environ is None else environ
    dn2 = digi_env.gen_for_image(
        digi_env.ready_inputs(environ, device="dn2")["DSP image"]
    )
    gen1 = (
        pathlib.Path(environ["SHARC_GEN_DIR_DN2"])
        if environ.get("SHARC_GEN_DIR_DN2")
        else pathlib.Path(environ["SHARC_GEN_DIR"])
        if environ.get("SHARC_GEN_DIR")
        else (dn2 or DEFAULT_GENERATED)
    )
    gen2 = second_generated(environ)
    if gen2 is None:
        raise SystemExit(
            "no generated DT2 core registered for the DT2 DSP image "
            "(mise run perf:aot -- dt2 --card-image IMG, or set SHARC_GEN_DIR_DT2)"
        )
    for name, gen in (("DN2", gen1), ("DT2", gen2)):
        if not gen.is_dir():
            raise SystemExit(f"generated {name} core not found: {gen}")
    return gen1, gen2


def rustc_version() -> str:
    rustc = toolchain_dir() / "bin" / "rustc"
    return subprocess.run(
        [str(rustc), "-vV"], capture_output=True, text=True, check=True
    ).stdout


def sha256_file(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


class FileHasher:
    """sha256 of files, memoised on (size, mtime_ns) in a JSON cache."""

    def __init__(self, cache_path: pathlib.Path) -> None:
        self.cache_path = cache_path
        try:
            self.old: dict[str, list[object]] = json.loads(cache_path.read_text())
        except (OSError, ValueError):
            self.old = {}
        self.new: dict[str, list[object]] = {}

    def digest(self, path: pathlib.Path) -> str:
        st = path.stat()
        key = str(path)
        hit = self.old.get(key)
        if hit and hit[0] == st.st_size and hit[1] == st.st_mtime_ns:
            self.new[key] = hit
            return str(hit[2])
        sha = sha256_file(path)
        self.new[key] = [st.st_size, st.st_mtime_ns, sha]
        return sha

    def save(self) -> None:
        if self.new == self.old:
            return
        self.cache_path.parent.mkdir(parents=True, exist_ok=True)
        # The cache only saves time. The cache file is shared by all lanes: write a unique temp file and
        # rename it, so a concurrent writer cannot remove ours. A lost update is acceptable (it is rebuilt).
        tmp = self.cache_path.with_name(f"{self.cache_path.name}.{os.getpid()}.tmp")
        try:
            tmp.write_text(json.dumps(self.new))
            tmp.replace(self.cache_path)
        except OSError:
            tmp.unlink(missing_ok=True)


def tree_files(top: pathlib.Path) -> list[pathlib.Path]:
    found: list[pathlib.Path] = []
    for dirpath, dirnames, filenames in os.walk(top):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        found.extend(
            pathlib.Path(dirpath) / n for n in sorted(filenames) if n not in SKIP_FILES
        )
    return found





























def _pgo_tiers(environ: dict[str, str] | os._Environ[str] | None):
    environ = os.environ if environ is None else environ
    return digi_env.resolve_tiers("pgo", digi_env.firmware(environ), "", environ)


def fast_regions(environ: dict[str, str] | os._Environ[str] | None = None) -> str:
    """The fast-tier region list a coupled run uses ("" when off).

    Rules in `emulator_config.resolve`; the firmware is DIGI_EMU_SYX, then DIGI_COUPLED_SYX.
    An explicit SHARC_FAST_REGIONS wins even under DIGI_EMU_FAST=0.
    """
    return _pgo_tiers(environ).effective("SHARC_FAST_REGIONS")


def fallback_regions(environ: dict[str, str] | os._Environ[str] | None = None) -> str:
    """Runtime fallback list, respecting explicit fast-region diagnostics."""
    return _pgo_tiers(environ).effective("SHARC_FAST_FALLBACK_REGIONS")


def blocktrans_roots(environ: dict[str, str] | os._Environ[str] | None = None) -> str:
    """The SHARC_BLOCKTRANS cluster roots a coupled run uses ("" when none)."""
    return _pgo_tiers(environ).effective("SHARC_BLOCKTRANS")






PROFILE_STORE_NAME = "pgo-profiles"


def profile_store_root() -> pathlib.Path:
    """The one store of trained profiles for every worktree of the clone: ``<git common dir>/pgo-profiles``
    (``DIGI_PGO_PROFILE_STORE`` moves it, tests only)."""
    return store.store_root(PROFILE_STORE_NAME, "DIGI_PGO_PROFILE_STORE")


def store_dir(device: str = "dn2", triple: str = TRIPLE) -> pathlib.Path:
    """Where the profile of DEVICE lives: the owner of every path to a profile, its by-key record and manifest.json.
    Experiment output (train logs, hash cache) stays in the worktree's :func:`state_dir`."""
    return profile_store_root() / device / triple


def publish_profile(merged: pathlib.Path, device: str) -> pathlib.Path:
    """Move the merged profile into the store, content addressed. The file appears under its final name by one rename in
    the store's own directory, so a reader sees a whole profile or none."""
    digest = sha256_file(merged)
    profiles = store_dir(device) / "profiles"
    profiles.mkdir(parents=True, exist_ok=True)
    final = profiles / f"{digest}.profdata"
    tmp = profiles / f".{digest}.{os.getpid()}.tmp"
    shutil.copyfile(merged, tmp)
    os.replace(tmp, final)
    merged.unlink(missing_ok=True)
    return final


def evict_store(device: str, keep_key: str, now: float | None = None) -> list[str]:
    """Keep the ``store.KEEP`` newest by-key records of DEVICE, KEEP_KEY, the manifest's key and every record younger
    than ``store.FRESH_SECONDS``; remove the others and the profiles no kept record names. Returns the removed keys."""
    now = time.time() if now is None else now
    base = store_dir(device)
    records = []
    for entry in _entries(base / "by-key"):
        if entry.suffix != ".json" or not entry.is_file():
            continue
        try:
            records.append((entry.stat().st_mtime, entry))
        except OSError:
            continue
    records.sort(key=lambda item: (item[0], item[1].name), reverse=True)
    manifest = wb_pgo.record(device)["record"] or {}
    pinned = {keep_key, str(manifest.get("key"))}
    removed, kept_profiles = [], set()
    for rank, (used, entry) in enumerate(records):
        if (
            rank < store.KEEP
            or entry.stem in pinned
            or now - used < store.FRESH_SECONDS
        ):
            with contextlib.suppress(OSError, ValueError):
                kept_profiles.add(_profile_name(json.loads(entry.read_text())))
            continue
        entry.unlink(missing_ok=True)
        removed.append(entry.stem)
    if removed:
        kept_profiles.add(_profile_name(manifest))
        for profile in _entries(base / "profiles"):
            base_name = profile.name.split(".profdata")[0] + ".profdata"
            if (
                profile.name.startswith(".")
                or base_name in kept_profiles
                or now - profile.stat().st_mtime < store.FRESH_SECONDS
            ):
                continue
            profile.unlink(missing_ok=True)
    return removed






def by_key_dir(device: str = "dn2") -> pathlib.Path:
    return store_dir(device) / "by-key"




def write_json_atomic(path: pathlib.Path, data: dict[str, object]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + f".{os.getpid()}.tmp")
    tmp.write_text(json.dumps(data, indent=2) + "\n")
    tmp.replace(path)


def in_linked_worktree() -> bool:
    """True in a linked git worktree (a lane), as native_target decides it."""
    return bool(native_target().IS_WORKTREE)


def train_command(device: str, set_current: bool = False) -> str:
    """The ``train`` command line for DEVICE as a user types it."""
    args = "" if device == "dn2" else f" --device {device}"
    flag = " --set-current" if set_current else ""
    return f"uv run python -m tools.emulator.native_pgo train{args}{flag}"


def not_current_notice(device: str, key: str) -> str:
    """The closing line of a lane training that left manifest.json unchanged."""
    return (
        f"WARNING: the {device} profile {key[:16]} is NOT current for the launcher "
        "(manifest.json is unchanged, so a launcher build reports a stale profile "
        f"and uses the newest one). To make it current, run: {train_command(device, True)}"
    )


def decide_set_current(
    set_current: bool, at_main: bool, head: str | None, origin_main: str | None
) -> bool:
    """--set-current, or --set-current-at-main when HEAD is origin/main's commit."""
    if set_current:
        return True
    return at_main and head is not None and head == origin_main


def git_rev(ref: str) -> str | None:
    done = subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", ref],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    return done.stdout.strip() if done.returncode == 0 else None


def save_manifest(
    device: str, manifest: dict[str, object], set_current: bool = False
) -> None:
    """Record a trained profile: always ``by-key/<key>.json``, and ``manifest.json``
    from the main tree or with SET_CURRENT.

    ``manifest.json`` is one file per device that every worktree reads, so a lane
    that trained must not take it over silently. Its profile stays reachable: any
    tree whose current key equals the trained key finds it in by-key (see :func:`resolve`).
    """
    state = store_dir(device)
    key = str(manifest["key"])
    manifest = {"trained_at": time.time(), **manifest}
    write_json_atomic(by_key_dir(device) / f"{key}.json", manifest)
    if set_current or not in_linked_worktree():
        write_json_atomic(state / "manifest.json", manifest)
        print(f"wrote by-key/{key[:16]}.json and manifest.json")
    else:
        print(
            f"linked worktree: wrote by-key/{key[:16]}.json only; manifest.json "
            "is unchanged (--set-current overwrites it)"
        )
        print(not_current_notice(device, key))
    evicted = evict_store(device, key)
    if evicted:
        print(f"profile store: evicted {len(evicted)} old keys")
    link_current(device)






















@dataclasses.dataclass
class LaunchPlan:
    prefix: list[str]
    cargo_args: list[str]
    env: dict[str, str]
    profdata: str = ""  # the profile of the plan: the core libraries of its devices are built with it too
    device: str = "dn2"  # the training target of the profile: dn2, dt2 or both








def pgo_variant(
    environ: dict[str, str] | os._Environ[str] | None = None, device: str = "dn2"
) -> str:
    """Target-dir variant of the launcher's profile-use build.

    DIGI_EMU_PGO_VARIANT builds somewhere else (a scratch copy for a
    measurement); the default ``pgo-use`` belongs to the launcher. The host holds no generated core, so
    every device builds into the same key dir: the DN2 profile keeps ``pgo-use``, the others get ``pgo-use-<device>``
    (a profile is a RUSTFLAGS value; one dir for two profiles would rebuild at every switch).
    """
    environ = os.environ if environ is None else environ
    return environ.get("DIGI_EMU_PGO_VARIANT") or (
        "pgo-use" if device == "dn2" else f"pgo-use-{device}"
    )


def plan_for(
    profdata: str,
    environ: dict[str, str] | os._Environ[str] | None = None,
    device: str = "dn2",
) -> LaunchPlan:
    environ = os.environ if environ is None else environ
    return LaunchPlan(
        prefix=["rustup", "run", TOOLCHAIN],
        cargo_args=[
            "--target",
            TRIPLE,
            "--target-dir",
            str(native_target().target_dir("", pgo_variant(environ, device))),
        ],
        env={"RUSTFLAGS": profile_use_flags(profdata), "RUSTC": toolchain_rustc()},
        profdata=profdata,
        device=device,
    )


def pgo_state(
    environ: dict[str, str] | os._Environ[str] | None = None,
    device: str = "dn2",
) -> tuple[str, str]:
    """The launcher's view of the profile: (state, detail), from `wb pgo resolve` (the policy is tools/devtools/pgo/resolve.mjs).

    State is off (DIGI_EMU_PGO=0, a host without PGO or a target without a profile: stay silent), skipped (RUSTFLAGS is set), no-core,
    ok, stale or missing."""
    found = wb_pgo.resolve(device, environ)
    return found["state"], found["detail"]


def current_profile(
    device: str = "dn2",
    gen: pathlib.Path | None = None,
    gen2: pathlib.Path | None = None,
) -> str | None:
    """The profile file for this tree (exact by-key match, else the newest stored one, even when stale), or None."""
    return wb_pgo.check(device, gen, gen2).get("profile")


def profile_use_flags(profdata: str, resolve: bool = True) -> str:
    """The RUSTFLAGS text of a profile-use build; a cache key passes a stand-in for the path (`resolve=False`)."""
    return wb_pgo.use_flags(profdata, stand_in=not resolve)


def link_current(device: str) -> None:
    wb_pgo.link_current(device)


def launch_plan(
    environ: dict[str, str] | os._Environ[str] | None = None,
    device: str = "dn2",
    required: bool = True,
) -> tuple[LaunchPlan | None, str]:
    """Decide whether the launcher can use the PGO build; returns (plan, notice) as `wb pgo resolve` decides.

    A stale profile is used with its one warning; a missing profile or core raises SystemExit unless REQUIRED is false, which gives
    (None, the message). (None, "") means build plain by design. RUSTFLAGS set gives (None, notice)."""
    found = wb_pgo.resolve(device, environ)
    if found["state"] == "off":
        return None, ""
    if found["error"]:
        if required:
            raise SystemExit(found["error"])
        return None, found["error"]
    if found["state"] == "skipped":
        return None, found["warning"]
    plan = plan_for(found["profile"], environ, device)
    return plan, found["info"] or found["warning"]


def profile_for_tests(
    device: str,
    gen: pathlib.Path,
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> tuple[str | None, str, str]:
    """(profile or None, state, message) for a test build of DEVICE's core GEN.

    state is ok, stale (the newest profile is returned, the message is the warning) or off (no profile by design:
    DIGI_EMU_PGO=0, a host or a target without PGO). A device with PGO and no profile raises SystemExit."""
    found = wb_pgo.resolve(device, environ, gen=gen)
    if found["state"] == "off":
        return None, "off", ""
    if found["error"]:
        raise SystemExit(found["error"])
    return found["profile"], found["state"], found["warning"]


def profile_devices(device: str) -> tuple[str, ...]:
    """The devices whose core library a profile of training target DEVICE covers: `both` trained both libraries, `dn2` and
    `dt2` one each (a profile of another device's core would match nothing in it)."""
    return ("dn2", "dt2") if device == BOTH else (device,)


def library_profiles(
    plan: LaunchPlan | None, environ: dict[str, str] | os._Environ[str] | None = None
) -> dict[str, pathlib.Path]:
    """device -> the PGO profile its core library is built with, for a launch with PLAN (None, or a profile that is not
    fresh: nothing, the plain libraries). One helper for the launcher, `verify_build` and the daemons."""
    if plan is None or not plan.profdata:
        return {}
    return {d: pathlib.Path(plan.profdata) for d in profile_devices(plan.device)}


def fresh_profiles(
    devices: tuple[str, ...] | list[str],
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> dict[str, pathlib.Path]:
    """device -> its profile (ok or stale): the `both` profile when it exists and covers the device, else the device's
    own; a device without one has no PGO target (Syntakt) or raises, as :func:`launch_plan` does for a missing one."""
    environ = os.environ if environ is None else environ
    found: dict[str, pathlib.Path] = {}
    for target in (BOTH, *devices):
        try:
            plan, _ = launch_plan(environ, target, required=target != BOTH)
        except SystemExit:  # `both` needs both generated cores
            if target != BOTH:
                raise
            continue
        for device, path in library_profiles(plan, environ).items():
            if device in devices:
                found.setdefault(device, path)
    return found


_REPORTED: list[str] = []


def report_profile(state: str, message: str) -> None:
    """The stale warning of :func:`profile_for_tests`: one line per process on stderr, however many builds."""
    if state == "stale" and not _REPORTED:
        _REPORTED.append(message)
        print(message, file=sys.stderr, flush=True)


def fallback_notice(status: str, detail: str) -> str:
    """The line for a launch that builds without PGO against policy: RUSTFLAGS is set, or the training failed."""
    what = detail if status == "failed" else f"({detail})"
    return f"WARNING: native PGO: {status} {what}; building without PGO (about 30% slower DSP)"


def training_blocker(
    environ: dict[str, str] | os._Environ[str] | None = None, device: str = "dn2"
) -> str:
    """Why `train` cannot run here ("" when it can)."""
    try:
        if device == BOTH:
            gen1, gen2 = both_generated(environ)
            digi_env.check_generated(gen1, environ)
            digi_env.check_generated(gen2, environ)
            for fixture_device in digi_env.SLOT_DEVICES:
                load_fixture(fixture_device)
        elif device == "dt2":
            digi_env.check_generated(dt2_generated(), environ)
        else:
            require_inputs(generated_dir(environ))
    except SystemExit as exc:
        return str(exc)
    return ""




# --- crate-hash guard ------------------------------------------------------------

# PGO matches functions by mangled name, and a v0 name embeds the crate
# disambiguator (`Cs<hash>_<len><name>`). A profile trained from a build whose
# crate hashes differ from the app's silently applies to nothing.
GUARDED_CRATES = (
    "sharc_native",
    "sharc_gen",
    "sharc_rt",
    "elektron_native_boot",
    "sharc_peer",
)
CRATE_NAME_RE = re.compile(
    r"C[sc]([0-9A-Za-z]+)_("
    + "|".join(f"{len(name)}{name}" for name in GUARDED_CRATES)
    + r")"
)


def crates_in(text: str) -> dict[str, set[str]]:
    """Crate name -> disambiguators seen in v0-mangled names in `text`."""
    found: dict[str, set[str]] = {}
    for match in CRATE_NAME_RE.finditer(text):
        name = match.group(2).lstrip("0123456789")
        found.setdefault(name, set()).add(match.group(1))
    return found


def profile_crates(profdata: str | os.PathLike[str]) -> dict[str, set[str]]:
    """Guarded crate disambiguators in a profile (cached as <profdata>.crates.json)."""
    profdata = pathlib.Path(profdata)
    cache = profdata.with_name(profdata.name + ".crates.json")
    try:
        if cache.stat().st_mtime >= profdata.stat().st_mtime:
            return {k: set(v) for k, v in json.loads(cache.read_text()).items()}
    except (OSError, ValueError):
        pass
    shown = subprocess.run(
        [str(llvm_profdata()), "show", "--all-functions", str(profdata)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    found = crates_in(shown)
    with contextlib.suppress(OSError):
        cache.write_text(json.dumps({k: sorted(v) for k, v in found.items()}))
    return found


def binary_crates(path: str | os.PathLike[str]) -> dict[str, set[str]]:
    """Guarded crate disambiguators in a binary's symbols (via nm)."""
    shown = subprocess.run(
        ["nm", str(path)], check=True, capture_output=True, text=True
    ).stdout
    return crates_in(shown)


# A DT2 profile is trained on coupled-run, not on the desktop app, so the
# app's own boot crate never matches it; the engine crates carry the DSP cost.
# The two-core profile is trained on coupled-run too.
DT2_APP_UNPROFILED = ("elektron_native_boot",)


def crate_mismatches(
    profile: dict[str, set[str]],
    binary: dict[str, set[str]],
    ignore: tuple[str, ...] = (),
) -> list[str]:
    """One "MISMATCH crate X: ..." line per crate whose hashes do not overlap."""
    lines = []
    for name in GUARDED_CRATES:
        if name in ignore:
            continue
        want, have = profile.get(name, set()), binary.get(name, set())
        if want and have and not want & have:
            lines.append(
                f"MISMATCH crate {name}: profile {sorted(want)} binary {sorted(have)}"
            )
    return lines


def pgo_binary(
    environ: dict[str, str] | os._Environ[str] | None = None, device: str = "dn2"
) -> pathlib.Path:
    """The app binary the launcher's PGO build produces for DEVICE's profile."""
    target = native_target().target_dir("", pgo_variant(environ, device))
    return pathlib.Path(target) / TRIPLE / "release" / "digikit"


def verify_binary(
    binary: pathlib.Path, profdata: str | os.PathLike[str], device: str = "dn2"
) -> list[str]:
    """Mismatch lines for `binary` against `profdata` (empty when they match).

    For DT2 and the two-core build the app's boot crate is expected to differ
    (see DT2_APP_UNPROFILED).
    """
    return crate_mismatches(
        profile_crates(profdata),
        binary_crates(binary),
        DT2_APP_UNPROFILED if device in ("dt2", BOTH) else (),
    )


# --- training and benchmarking -------------------------------------------------


def toolchain_rustc() -> str:
    """The rustup toolchain's rustc, for RUSTC in every build.

    Cargo otherwise takes `rustc` from PATH. A Homebrew rustc of the same
    version (`1.98.1 (...) (Homebrew)`) mangles every crate differently, so a
    profile trained with one compiler never matches a build made with the
    other, and PGO silently does nothing.
    """
    rustc = digi_env.toolchain_rustc()
    if not rustc:
        raise SystemExit(
            f"rustup toolchain {TOOLCHAIN} not found (rustup toolchain install "
            f"{TOOLCHAIN})"
        )
    return rustc


def base_env() -> dict[str, str]:
    """The environment of a host build: the process's without RUSTFLAGS, no `SHARC_GEN_DIR` (a host links no generated core)."""
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")
    }
    env.pop("SHARC_GEN_DIR", None)
    env["RUSTC"] = toolchain_rustc()
    return env


def run_env(deps_dir: pathlib.Path) -> dict[str, str]:
    return {
        "DYLD_LIBRARY_PATH": str(deps_dir),
        "NOTE_EVENTS": "trig",
        "DIGI_COUPLED_FIXTURES": os.environ.get("DIGI_COUPLED_FIXTURES", str(READY)),
        "DIGI_COUPLED_SYX": str(digi_env.firmware()),
        "DN2_PROFILE_LINK": "1",
        "SHARC_FAST_FALLBACK_REGIONS": fallback_regions(),
    }


def build_tests(
    target_dir: pathlib.Path,
    rustflags: str | None,
    gen: pathlib.Path,
    log: pathlib.Path,
    app: bool = False,
) -> pathlib.Path:
    """Build the workload test binary, or with app=True the desktop app binary."""
    # the desktop crate embeds the UI dist
    if not (ROOT / "apps/desktop/ui/dist/index.html").is_file():
        raise SystemExit(
            "apps/desktop/ui/dist is missing: run `mise run workbench:inputs`"
        )
    env = base_env()
    if rustflags:
        env["RUSTFLAGS"] = rustflags
    command = [
        "rustup",
        "run",
        TOOLCHAIN,
        "cargo",
        *(["build", "--bin", "digikit"] if app else ["test", "--no-run"]),
        "--release",
        "--locked",
        "--manifest-path",
        MANIFEST_PATH,
        "--features",
        FEATURES,
        # RUSTFLAGS builds use --target so the flags skip build scripts; the
        # plain build has none, and shares its key dir with the desktop app.
        *(["--target", TRIPLE] if rustflags else []),
        "--target-dir",
        str(target_dir),
        "--message-format=json",
    ]
    log.parent.mkdir(parents=True, exist_ok=True)
    with benchlock("shared", "pgo cargo build"), log.open("w") as handle:
        proc = subprocess.run(
            command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=handle, text=True
        )
    if proc.returncode:
        tail = "".join(log.read_text().splitlines(keepends=True)[-30:])
        raise SystemExit(f"test build failed (see {log}):\n{tail}")
    found = []
    for line in proc.stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if (
            message.get("reason") == "compiler-artifact"
            and message.get("executable")
            and bool(message.get("profile", {}).get("test")) != app
            and (not app or "bin" in message.get("target", {}).get("kind", []))
            and "digiemu-desktop" in message.get("package_id", "")
        ):
            found.append(pathlib.Path(message["executable"]))
    if len(found) != 1:
        raise SystemExit(
            f"expected one digiemu-desktop {'app' if app else 'test'} binary, found {found}"
        )
    return found[0]


@dataclasses.dataclass
class Result:
    elapsed: float
    dsp_ns: int
    frames: int
    user: float
    sys: float
    real: float
    line: str


def run_workload(
    binary: pathlib.Path,
    log: pathlib.Path,
    extra_env: dict[str, str] | None = None,
    app: bool = False,
) -> Result:
    """Run the workload under /usr/bin/time and enforce the gates."""
    env_pairs = {
        **run_env(binary.parent),
        **(extra_env or {}),
    }
    env_pairs.update(
        core_library_env("dn2", {**os.environ, **env_pairs})
    )  # the workload is the DN2 one
    env_pairs["SHARC_FAST_FALLBACK_REGIONS"] = fallback_regions(
        {**os.environ, **(extra_env or {})}
    )
    command = [
        "/usr/bin/time",
        "-lp",
        "env",
        *(f"{k}={v}" for k, v in env_pairs.items()),
        str(binary),
        *(
            ["--pgo-train"]
            if app
            else [TEST_NAME, "--ignored", "--nocapture", "--test-threads=1"]
        ),
    ]
    proc = subprocess.run(
        command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True
    )
    log.write_text(proc.stdout)
    if proc.returncode:
        raise SystemExit(
            f"workload failed (exit {proc.returncode}), see {log}:\n"
            + "\n".join(proc.stdout.splitlines()[-25:])
        )
    text = proc.stdout

    def grab(pattern: str) -> str:
        found = re.search(pattern, text)
        if not found:
            raise SystemExit(f"gate: {pattern!r} not found in {log}")
        return found.group(1)

    result = Result(
        elapsed=float(grab(r"coupled_workload_elapsed_seconds=([0-9.]+)")),
        dsp_ns=int(grab(r"worker_dsp_ns: (\d+)")),
        frames=int(grab(r"frames_completed: (\d+)")),
        user=float(grab(r"(?m)^user\s+([0-9.]+)")),
        sys=float(grab(r"(?m)^sys\s+([0-9.]+)")),
        real=float(grab(r"(?m)^real\s+([0-9.]+)")),
        line=next(
            line
            for line in text.splitlines()
            if line.startswith("native_audio_link_timing_window=")
        ),
    )
    if result.frames != EXPECTED_FRAMES:
        raise SystemExit(
            f"gate: frames_completed {result.frames} != {EXPECTED_FRAMES} in {log}"
        )
    return result


def require_inputs(gen: pathlib.Path) -> None:
    if not supported_host():
        raise SystemExit("native PGO is only set up for aarch64 macOS")
    if not toolchain_dir().is_dir():
        raise SystemExit(f"missing rustup toolchain {toolchain_dir()}")
    if not gen.is_dir():
        raise SystemExit(f"generated DN2 core not found: {gen} (set SHARC_GEN_DIR)")
    digi_env.check_generated(gen)
    for path in (
        run_env(pathlib.Path("."))["DIGI_COUPLED_FIXTURES"],
        run_env(pathlib.Path("."))["DIGI_COUPLED_SYX"],
    ):
        if not pathlib.Path(path).exists():
            raise SystemExit(f"missing private input {path}")


class Phases:
    """Wall seconds per training step: printed as each ends (so they are in the log) and recorded in the manifest."""

    def __init__(self) -> None:
        self.seconds: dict[str, float] = {}
        self._t = time.monotonic()
        self._start = self._t

    def done(self, name: str) -> None:
        now = time.monotonic()
        self.seconds[name] = round(now - self._t, 2)
        self._t = now
        print(f"phase {name}: {self.seconds[name]} s", flush=True)

    def total(self) -> float:
        return round(time.monotonic() - self._start, 1)


def flag_raw_dir(target: pathlib.Path) -> pathlib.Path:
    """The fixed `-Cprofile-generate=` directory of an instrumented host target dir.

    The path is part of the build's RUSTFLAGS, and cargo rebuilds every crate when the flags change, so it must be the
    same in every training. Nothing is written here: a training names its own output through LLVM_PROFILE_FILE, which
    wins over this path (see `fresh_run_dir`).
    """
    raw = target / "profraw"
    raw.mkdir(parents=True, exist_ok=True)
    return raw


def fresh_run_dir(state: pathlib.Path) -> pathlib.Path:
    """An empty directory for the .profraw files of this training only (LLVM_PROFILE_FILE), under the state dir, so
    two trainings never mix files and nothing is cleared inside a cargo target dir. `native_pgo clean` collects the
    directory of a crashed run (``raw-*``)."""
    run = state / f"raw-{os.getpid()}"
    shutil.rmtree(run, ignore_errors=True)
    run.mkdir(parents=True)
    return run


def library_raw_dir(device: str, gen: pathlib.Path) -> pathlib.Path:
    """The fixed `-Cprofile-generate=` directory of DEVICE's instrumented library: one per library target dir, never
    cleared and never read. A training names its own output through LLVM_PROFILE_FILE, which wins over this path, so the
    flag is identical in every training and cargo keeps the compiled library."""
    return native_target().target_dir(gen, "pgo-lib-instrument") / "profraw"


def instrumented_library(
    device: str, gen: pathlib.Path, log: pathlib.Path
) -> pathlib.Path:
    """DEVICE's core library built with `-Cprofile-generate` (a fixed dir, see library_raw_dir): restored from the
    instrument store when its key is there, else built once in the lane's pgo-lib-instrument dir and inserted. A training
    run loads it through DIGI_SHARC_CORE_LIB_<DEV>; the profile then holds the counters of the DSP hot loop."""
    import functools

    from tools.devtools import core_store

    digi_env.check_generated(gen)

    def resolve():
        plan = core_store.build_plan(
            device, gen=gen, instrument=library_raw_dir(device, gen)
        )
        return plan, core_store.key_inputs(
            plan, digi_env.TRIPLE, digi_env.rustc_version()
        )

    try:
        return core_store.ensure_core(
            device,
            core_store.instrument_store_root(),
            resolve=resolve,
            build=functools.partial(core_store.build_core, log=log),
            worktrees=[],  # no pins in this store; `store.evict` keeps the last KEEP keys
        )
    except core_store.CoreStoreError as exc:
        raise SystemExit(
            f"instrumented {device} core library failed (see {log}): {exc}"
        ) from exc


def fixture_content(records: dict | None) -> dict | None:
    """The part of fixture records that says what the runs replay (not where the fixture lies: a lane has its own copy)."""
    if records is None:
        return None
    return {
        name: {
            "sha256": (record or {}).get("sha256"),
            "firmware_version": (record or {}).get("firmware_version"),
        }
        for name, record in records.items()
    }


def current_training(
    device: str,
    key: str,
    force: bool,
    set_current: bool,
    inputs: dict,
    desktop: str | None = None,
    fixtures: dict | None = None,
) -> bool:
    """True when `by-key/<key>.json` has its profile file and nothing the key does not cover differs: the training is skipped.

    The key covers sources, workspace, gen, rustc, triple, features and the workload NAME. The manifest also records what
    the key leaves out (:func:`training_inputs`: workload files, ready inputs and card, region lists), the desktop digest
    (dn2) and the fixture content (both); all are compared here, and a manifest without them is not current. A workload
    that changes in a way none of them sees needs --force. Nothing is written unless SET_CURRENT applies."""
    if force:
        return False
    found = wb_pgo.record(device, key)
    manifest = found["record"]
    if manifest is None or not pathlib.Path(found["profile"]).is_file():
        return False
    if manifest.get("inputs") != inputs:
        return False
    if desktop is not None and manifest.get("desktop_sha256") != desktop:
        return False
    if fixtures is not None and fixture_content(
        manifest.get("fixtures")
    ) != fixture_content(fixtures):
        return False
    if set_current:
        save_manifest(
            device, manifest, True
        )  # --set-current(-at-main) still applies to an existing profile
    print(
        f"{device} profile {key[:16]} is current: training skipped (--force trains again)",
        flush=True,
    )
    return True


def text_digest(value: object) -> str:
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def training_inputs(
    device: str, hasher: FileHasher, regions: object, runs: int
) -> dict[str, object]:
    """Digests of what a training of DEVICE reads that the profile key does not hold: the scenario files it plays, the ready
    inputs (and card) it boots, and the region lists (REGIONS: they decide which DSP code runs as generated blocks, so they
    shape the counters), and the run settings (RUNS and the workload lists). Stored in the manifest as `inputs` and compared by :func:`current_training`. The scenario files
    are hashed alone: what they import is not followed."""
    scenarios = {
        "dn2": [],
        "dt2": [f for f, _ in DT2_WORKLOAD],
        BOTH: [f for f, _ in (*DN2_WORKLOAD, *DT2_WORKLOAD)]
        + [f for f, _, _ in REPLAYS.values()],
    }[device]
    workload = {
        "dn2": [WORKLOAD, EXPECTED_FRAMES],
        "dt2": DT2_WORKLOAD,
        BOTH: [DN2_WORKLOAD, DT2_WORKLOAD, REPLAYS],
    }[device]
    ready: dict[str, pathlib.Path] = {}
    if device in ("dn2", BOTH):
        ready.update(
            {f"dn2 {k}": v for k, v in digi_env.ready_inputs(device="dn2").items()}
        )
    if device == "dn2":
        for path in tree_files(
            pathlib.Path(os.environ.get("DIGI_COUPLED_FIXTURES", str(READY)))
        ):
            ready[f"fixtures {path.name}"] = path
    if device in ("dt2", BOTH):
        from tools.emulator import dt2_sample_check

        found, card_args = dt2_sample_check.card_inputs()
        ready.update({f"dt2 {k}": v for k, v in found.items()})
        ready["dt2 card"] = pathlib.Path(card_args[card_args.index("--card-image") + 1])
    return {
        "scenarios": {f: hasher.digest(ROOT / f) for f in sorted(set(scenarios))},
        "ready": {
            name: hasher.digest(pathlib.Path(path))
            for name, path in sorted(ready.items())
        },
        "regions": text_digest(regions),
        "runs": runs,
        "workload": text_digest(workload),
    }


def dt2_fast_env() -> dict[str, str]:
    """The region lists and block-translation roots a DT2 training run gets."""
    return {
        key: value
        for key, value in coupled_module()
        .run_env(syx=coupled_module().inputs("dt2")["firmware"])
        .items()
        if key.startswith(("SHARC_FAST_", "SHARC_BLOCKTRANS"))
    }


def cmd_train(args: argparse.Namespace) -> None:
    gen = generated_dir()
    require_inputs(gen)
    state = state_dir()
    phases = Phases()
    hasher = FileHasher(state / "hash-cache-train.json")
    fast = fast_regions()
    blocktrans = blocktrans_roots()
    info = wb_pgo.key("dn2", gen)
    components, nfiles, desktop = info["components"], info["files"], info["desktop"]
    inputs = training_inputs(
        "dn2", hasher, [fast, fallback_regions(), blocktrans], args.runs
    )
    hasher.save()
    key = info["key"]
    phases.done("key")
    if current_training(
        "dn2", key, args.force, args.set_current, inputs, desktop=desktop
    ):
        return

    target = native_target().target_dir("", "pgo-instrument")
    flag = flag_raw_dir(target)
    binary = build_tests(
        target,
        f"-Cprofile-generate={flag}",
        gen,
        state / "instrument-build.log",
        app=True,
    )
    phases.done("host-build")
    library = instrumented_library("dn2", gen, state / "instrument-lib-dn2.log")
    phases.done("library-dn2")
    run_dir = fresh_run_dir(state)

    gates = []
    for number in range(1, args.runs + 1):
        with benchlock("shared", "pgo train"):
            result = run_workload(
                binary,
                state / f"train-{number}.log",
                {
                    "LLVM_PROFILE_FILE": str(run_dir / f"train-{number}-%m.profraw"),
                    "DIGI_SHARC_CORE_LIB_DN2": str(library),
                    "SHARC_FAST_REGIONS": fast,
                    "SHARC_FAST_FALLBACK_REGIONS": fallback_regions(),
                    "SHARC_BLOCKTRANS": blocktrans,
                },
                app=True,
            )
        gates.append(result.line)
        print(
            f"train run {number}: elapsed {result.elapsed:.3f} s frames {result.frames}",
            flush=True,
        )
    phases.done("runs")

    merged = run_dir / "merged.profdata"
    raws = sorted(str(p) for p in run_dir.glob("*.profraw"))
    if not raws:
        raise SystemExit("training produced no .profraw files")
    merge = [str(llvm_profdata()), "merge", "-o", str(merged), *raws]
    subprocess.run(merge, check=True)
    final = publish_profile(merged, "dn2")
    digest = final.stem
    shutil.rmtree(run_dir, ignore_errors=True)
    phases.done("merge")

    manifest = {
        "key": key,
        "components": components,
        "packages": info["packages"],
        "desktop_sha256": desktop,
        "inputs": inputs,
        "generated_dir": str(gen),
        "fallback_regions": fallback_regions(),
        "fast_regions": fast,
        "blocktrans": blocktrans,
        "file_count": nfiles,
        "rustc_vV": rustc_version(),
        "sysroot": str(toolchain_dir()),
        "triple": TRIPLE,
        "features": FEATURES,
        "profdata": {
            "path": str(final),
            "sha256": digest,
            "size": final.stat().st_size,
        },
        "train_commands": {
            "build_rustflags": f"-Cprofile-generate={flag}",
            "libraries": ["dn2"],
            "runs": args.runs,
            "merge": merge[:4] + ["<raw>..."],
            "workload": f"{WORKLOAD} --pgo-train",
        },
        "gate_lines": gates,
        "phase_seconds": phases.seconds,
        "created": datetime.datetime.now(datetime.UTC).isoformat(),
    }
    save_manifest("dn2", manifest, args.set_current)
    print(
        f"trained {final} ({final.stat().st_size} bytes) key {key[:16]} in {phases.total()} s"
    )
    auto_clean()




# `verify` exit code for a crate mismatch; any other non-zero exit (1, SystemExit) is an error, not a mismatch.
VERIFY_MISMATCH = 3


def cmd_verify(args: argparse.Namespace) -> int:
    environ = os.environ
    if args.device == BOTH:
        gen, _gen2 = both_generated()
        environ = {**os.environ, "SHARC_GEN_DIR": str(gen)}
    # The profile of this tree for DEVICE: its key holds the device's own core, so name it;
    # without it dt2 would hash the DN2 core, miss its by-key manifest and fall back to the shared manifest.json
    # (whatever tree trained last), and verify would compare the binary with another tree's profile.
    gen = device_generated(args.device) if args.device == "dt2" else None
    profile = current_profile(args.device, gen)
    profdata = pathlib.Path(profile) if profile else None
    if profdata is None:
        print("no trained profile to verify against")
        return 1
    binary = (
        pathlib.Path(args.binary) if args.binary else pgo_binary(environ, args.device)
    )
    if not binary.is_file():
        print(f"no binary at {binary}")
        return 1
    lines = verify_binary(binary, profdata, args.device)
    print("\n".join(lines) if lines else "ok")
    return VERIFY_MISMATCH if lines else 0


# --- DT2: instrumented coupled-run on the one-sample card -----------------------

def coupled_module():
    from tools.emulator import coupled as module

    return module


def dt2_generated() -> pathlib.Path:
    """The DT2 core of a training, lookup and `coupled-build` (see :func:`device_generated`)."""
    return device_generated("dt2")


def build_coupled(
    target_dir: pathlib.Path,
    rustflags: str | None,
    gen: pathlib.Path,
    log: pathlib.Path,
) -> pathlib.Path:
    """Build packages/emulator/coupled's ``coupled-run`` (RUSTFLAGS builds use --target). GEN only names the target dir
    and the key: the binary holds no generated core."""
    env = base_env()
    if rustflags:
        env["RUSTFLAGS"] = rustflags
    command = [
        "rustup", "run", TOOLCHAIN, "cargo", "build", "--release", "--locked",
        "--manifest-path", COUPLED_MANIFEST,
        "--features", f"{coupled_module().FEATURES},cf-profile",
        "--bin", coupled_module().BINARY_NAME,
        *(["--target", TRIPLE] if rustflags else []),
        "--target-dir", str(target_dir),
    ]  # fmt: skip
    log.parent.mkdir(parents=True, exist_ok=True)
    with benchlock("shared", "pgo coupled-run build"), log.open("w") as handle:
        done = subprocess.run(command, cwd=ROOT, env=env, stderr=handle)
    if done.returncode:
        tail = "".join(log.read_text().splitlines(keepends=True)[-30:])
        raise SystemExit(f"coupled-run build failed (see {log}):\n{tail}")
    binary = (
        target_dir
        / (TRIPLE if rustflags else "")
        / "release"
        / coupled_module().BINARY_NAME
    )
    if not binary.is_file():
        raise SystemExit(f"build left no binary at {binary}")
    return binary


@dataclasses.dataclass(frozen=True)
class WorkItem:
    """One training process: a coupled-run on one device's inputs and some scenarios of a file."""

    label: str
    device: str
    scenarios_file: str
    names: tuple[str, ...]
    input_args: tuple[str, ...]
    fast_syx: pathlib.Path
    seconds: float | None = None


def ready_args(
    inputs: dict[str, pathlib.Path], card_args: list[str]
) -> tuple[str, ...]:
    """The coupled-run input arguments of a ready state (and its `--card-image`)."""
    return (
        "--syx", str(inputs["firmware"]),
        "--dsp-image", str(inputs["DSP image"]),
        "--dsp-state", str(inputs["DSP state"]),
        "--cf-snapshot", str(inputs["CF snapshot"]),
        *card_args,
    )  # fmt: skip


def dt2_items() -> list[WorkItem]:
    """:data:`DT2_WORKLOAD` on the one-sample card's ready state."""
    from tools.emulator import dt2_sample_check

    inputs, card_args = dt2_sample_check.card_inputs()
    return [
        WorkItem(
            f"dt2-{pathlib.Path(file).stem}",
            "dt2",
            file,
            tuple(names),
            ready_args(inputs, card_args),
            inputs["firmware"],
        )
        for file, names in DT2_WORKLOAD
    ]


def core_library_env(
    device: str, environ: dict[str, str] | os._Environ[str] | None = None
) -> dict[str, str]:
    """`DIGI_SHARC_CORE_LIB_<DEV>` from the core store for a process that runs with ENVIRON (the binary holds no DSP core).
    A training run names the instrumented library in its environment; that wins and nothing is taken from the store."""
    from tools.devtools import core_store

    try:
        return core_store.library_env([device], environ=environ)
    except core_store.CoreStoreError as exc:
        raise SystemExit(f"native_pgo: {exc}") from exc


def run_items(
    binary: pathlib.Path,
    outdir: pathlib.Path,
    extra_env: dict[str, str],
    items: list[WorkItem],
    slots: bool = False,
) -> float:
    """Run the items once, one process each; seconds. A failed process or gate aborts.

    Each item gets the fast tiers of its firmware (``digi_env.fast_env``, as the launcher
    sets them). SLOTS names the two-core build: the lists then go to the engine slot of
    the item's device.
    """
    started = time.monotonic()
    for item in items:
        report = outdir / f"{item.label}.json"
        argv = [
            str(binary),
            *item.input_args,
            "--scenarios", str(coupled_module().scenario_path(ROOT / item.scenarios_file)),
            *(x for n in item.names for x in ("--scenario", n)),
            *(["--seconds", str(item.seconds)] if item.seconds is not None else []),
            "--out", str(report),
        ]  # fmt: skip
        env = {**os.environ, **extra_env}
        fast = digi_env.fast_env(env, syx=item.fast_syx, context="pgo")
        env.update(digi_env.slot_env(item.device, fast) if slots else fast)
        env.update(core_library_env(item.device, env))
        done = subprocess.run(
            argv,
            cwd=ROOT,
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            text=True,
        )
        if done.returncode or not report.is_file():
            raise SystemExit(
                f"{item.device.upper()} workload {item.label} failed (exit {done.returncode}):\n"
                + done.stderr[-1500:]
            )
        for sc in json.loads(report.read_text())["scenarios"]:
            if (sc.get("gates") or {}).get("ok") is False:
                raise SystemExit(
                    f"{item.device.upper()} workload gate failed: {sc['name']}"
                )
    return time.monotonic() - started


def run_dt2_workload(
    binary: pathlib.Path, outdir: pathlib.Path, extra_env: dict[str, str]
) -> float:
    """Run :data:`DT2_WORKLOAD` once (one process per scenario file); seconds."""
    return run_items(binary, outdir, extra_env, dt2_items())


def cmd_train_dt2(args: argparse.Namespace) -> None:
    gen = dt2_generated()
    digi_env.check_generated(gen)
    state = state_dir(device="dt2")
    phases = Phases()
    hasher = FileHasher(state / "hash-cache-train.json")
    info = wb_pgo.key("dt2", gen)
    components, nfiles = info["components"], info["files"]
    fast_env = dt2_fast_env()
    inputs = training_inputs("dt2", hasher, fast_env, args.runs)
    hasher.save()
    key = info["key"]
    phases.done("key")
    if current_training("dt2", key, args.force, args.set_current, inputs):
        return
    variant = args.variant or "pgo-dt2-instrument"
    target = native_target().target_dir("", variant)
    flag = flag_raw_dir(target)
    binary = build_coupled(
        target,
        f"-Cprofile-generate={flag}",
        gen,
        state / "instrument-build.log",
    )
    phases.done("host-build")
    library = instrumented_library("dt2", gen, state / "instrument-lib-dt2.log")
    phases.done("library-dt2")
    run_dir = fresh_run_dir(state)
    seconds = []
    for number in range(1, args.runs + 1):
        outdir = state / f"train-{number}"
        outdir.mkdir(exist_ok=True)
        with benchlock("shared", "pgo train dt2"):
            seconds.append(
                run_dt2_workload(
                    binary,
                    outdir,
                    {
                        "LLVM_PROFILE_FILE": str(
                            run_dir / f"train-{number}-%m.profraw"
                        ),
                        "DIGI_SHARC_CORE_LIB_DT2": str(library),
                    },
                )
            )
        print(f"train run {number}: {seconds[-1]:.1f} s", flush=True)
    phases.done("runs")
    raws = sorted(str(p) for p in run_dir.glob("*.profraw"))
    if not raws:
        raise SystemExit("training produced no .profraw files")
    merged = run_dir / "merged.profdata"
    merge = [str(llvm_profdata()), "merge", "-o", str(merged), *raws]
    subprocess.run(merge, check=True)
    final = publish_profile(merged, "dt2")
    digest = final.stem
    shutil.rmtree(run_dir, ignore_errors=True)
    phases.done("merge")
    manifest = {
        "key": key,
        "components": components,
        "packages": info["packages"],
        "generated_dir": str(gen),
        "fast_env": fast_env,
        "inputs": inputs,
        "file_count": nfiles,
        "rustc_vV": rustc_version(),
        "triple": TRIPLE,
        "profdata": {
            "path": str(final),
            "sha256": digest,
            "size": final.stat().st_size,
        },
        "train_commands": {
            "build_rustflags": f"-Cprofile-generate={flag}",
            "runs": args.runs,
            "workload": DT2_WORKLOAD,
        },
        "run_seconds": seconds,
        "phase_seconds": phases.seconds,
        "created": datetime.datetime.now(datetime.UTC).isoformat(),
    }
    save_manifest("dt2", manifest, args.set_current)
    print(
        f"trained {final} ({final.stat().st_size} bytes) key {key[:16]} "
        f"in {phases.total()} s"
    )
    auto_clean()




# --- both: the two-core build, instrumented coupled-run -------------------------

FIXTURE_ROOT = ROOT / "out" / "fixtures" / "runtime"
FIXTURE_FILES = ("firmware", "dsp_image", "dsp_state", "cf_snapshot", "card")


@dataclasses.dataclass(frozen=True)
class Fixture:
    """A runtime replay fixture (out/fixtures/runtime/<device>/, made by `mise run perf:fixture`)."""

    device: str
    directory: pathlib.Path
    files: dict[str, pathlib.Path | None]
    provenance: dict[str, object]

    def record(self) -> dict[str, object]:
        """What the profile manifest keeps of the fixture."""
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


RESET_FIXTURE_DIR = FIXTURE_ROOT / "dn2-reset"


def reset_fixture_present(directory: pathlib.Path | None = None) -> bool:
    """Is there a DN2 reset-state fixture (made by `runtime_fixture.ts --state reset`)? Cheap: no hashing."""
    try:
        provenance = json.loads(
            ((directory or RESET_FIXTURE_DIR) / "provenance.json").read_text()
        )
    except (OSError, ValueError):
        return False
    return provenance.get("state") == "reset"


def load_reset_fixture(directory: pathlib.Path | None = None) -> Fixture | None:
    """The DN2 reset-state fixture (the state after a guest soft reset, which users run), or None with one notice line.

    A fixture that is present but does not match its provenance is an error (the same as the other fixtures),
    so the workload identity never depends on a silently skipped input.
    """
    directory = directory or RESET_FIXTURE_DIR
    if not reset_fixture_present(directory):
        print(
            f"no DN2 reset fixture at {directory}; training without it "
            "(`node tools/devtools/runtime_fixture.ts --device dn2 --state reset`)"
        )
        return None
    return load_fixture("dn2", directory)




def both_items(
    fixtures: dict[str, Fixture], reset: Fixture | None = None
) -> list[WorkItem]:
    """The training workload of the two-core build: DN2 items, then DT2 items, then the replays (and the DN2 reset replay)."""
    inputs = digi_env.ready_inputs(device="dn2")
    missing = [f"{k}: {v}" for k, v in inputs.items() if not pathlib.Path(v).exists()]
    if missing:
        raise SystemExit("missing DN2 ready inputs:\n  " + "\n  ".join(missing))
    items = [
        WorkItem(
            f"dn2-{pathlib.Path(file).stem}",
            "dn2",
            file,
            tuple(names),
            ready_args(inputs, []),
            inputs["firmware"],
        )
        for file, names in DN2_WORKLOAD
    ]
    items += dt2_items()
    for device in digi_env.SLOT_DEVICES:
        file, name, seconds = REPLAYS[device]
        fixture = fixtures[device]
        firmware = fixture.files["firmware"]
        assert firmware is not None
        items.append(
            WorkItem(
                f"{device}-replay-{name}",
                device,
                file,
                (name,),
                fixture.input_args(),
                # The tier tables are keyed by the stock firmware.
                digi_env.base_firmware(firmware),
                seconds,
            )
        )
    if reset is not None:
        file, name, seconds = REPLAYS["dn2"]
        firmware = reset.files["firmware"]
        assert firmware is not None
        items.append(
            WorkItem(
                f"dn2-reset-replay-{name}",
                "dn2",
                file,
                (name,),
                reset.input_args(),
                digi_env.base_firmware(firmware),
                seconds,
            )
        )
    return items


def both_fast_env(items: list[WorkItem]) -> dict[str, dict[str, str]]:
    """The region lists and block-translation roots of each item of the two-core training, by item label."""
    return {
        item.label: {
            k: v
            for k, v in digi_env.slot_env(
                item.device, digi_env.fast_env(syx=item.fast_syx, context="pgo")
            ).items()
            if k.startswith(("SHARC_FAST_", "SHARC_BLOCKTRANS"))
        }
        for item in items
    }


def both_workload_text(items: list[WorkItem]) -> list[str]:
    return [f"{i.label}:{i.scenarios_file}={'+'.join(i.names)}" for i in items]


def cmd_train_both(args: argparse.Namespace) -> None:
    gen, gen2 = both_generated()
    digi_env.check_generated(gen)
    digi_env.check_generated(gen2)
    fixtures = {
        "dn2": load_fixture("dn2", args.fixture_dn2),
        "dt2": load_fixture("dt2", args.fixture_dt2),
    }
    reset = load_reset_fixture()
    items = both_items(fixtures, reset)
    state = state_dir(device=BOTH)
    phases = Phases()
    hasher = FileHasher(state / "hash-cache-train.json")
    info = wb_pgo.key(BOTH, gen, gen2)
    components, nfiles = info["components"], info["files"]
    fast_env = both_fast_env(items)
    inputs = training_inputs(BOTH, hasher, fast_env, args.runs)
    hasher.save()
    key = info["key"]
    phases.done("key")
    records = {
        **{device: fx.record() for device, fx in fixtures.items()},
        **({"dn2-reset": reset.record()} if reset is not None else {}),
    }
    if current_training(
        BOTH, key, args.force, args.set_current, inputs, fixtures=records
    ):
        return
    variant = args.variant or "pgo-both-instrument"
    target = native_target().target_dir("", variant)
    flag = flag_raw_dir(target)
    binary = build_coupled(
        target,
        f"-Cprofile-generate={flag}",
        gen,
        state / "instrument-build.log",
    )
    phases.done("host-build")
    libraries = {
        "dn2": instrumented_library("dn2", gen, state / "instrument-lib-dn2.log")
    }
    phases.done("library-dn2")
    libraries["dt2"] = instrumented_library(
        "dt2", gen2, state / "instrument-lib-dt2.log"
    )
    phases.done("library-dt2")
    run_dir = fresh_run_dir(state)
    seconds = []
    for number in range(1, args.runs + 1):
        outdir = state / f"train-{number}"
        outdir.mkdir(exist_ok=True)
        with benchlock("shared", "pgo train both"):
            seconds.append(
                run_items(
                    binary,
                    outdir,
                    {
                        "LLVM_PROFILE_FILE": str(
                            run_dir / f"train-{number}-%m.profraw"
                        ),
                        **{
                            f"DIGI_SHARC_CORE_LIB_{d.upper()}": str(p)
                            for d, p in libraries.items()
                        },
                    },
                    items,
                    slots=True,
                )
            )
        print(f"train run {number}: {seconds[-1]:.1f} s", flush=True)
    phases.done("runs")
    raws = sorted(str(p) for p in run_dir.glob("*.profraw"))
    if not raws:
        raise SystemExit("training produced no .profraw files")
    merged = run_dir / "merged.profdata"
    merge = [str(llvm_profdata()), "merge", "-o", str(merged), *raws]
    subprocess.run(merge, check=True)
    final = publish_profile(merged, "both")
    digest = final.stem
    shutil.rmtree(run_dir, ignore_errors=True)
    phases.done("merge")
    manifest = {
        "key": key,
        "components": components,
        "packages": info["packages"],
        # Device order: generated_dir is the DN2 core, generated_dir_2 the DT2 core.
        "generated_dir": str(gen),
        "generated_dir_2": str(gen2),
        "fast_env": fast_env,
        "inputs": inputs,
        "fixtures": records,
        "file_count": nfiles,
        "rustc_vV": rustc_version(),
        "triple": TRIPLE,
        "features": FEATURES,
        "profdata": {
            "path": str(final),
            "sha256": digest,
            "size": final.stat().st_size,
        },
        "train_commands": {
            "build_rustflags": f"-Cprofile-generate={flag}",
            "runs": args.runs,
            "workload": both_workload_text(items),
        },
        "run_seconds": seconds,
        "phase_seconds": phases.seconds,
        "created": datetime.datetime.now(datetime.UTC).isoformat(),
    }
    save_manifest(BOTH, manifest, args.set_current)
    print(
        f"trained {final} ({final.stat().st_size} bytes) key {key[:16]} "
        f"in {phases.total()} s"
    )
    auto_clean()




def cmd_coupled_build(args: argparse.Namespace) -> None:
    """Build ``coupled-run`` for a device's core (``both``: the two-core build), plain or with a profile."""
    gen2 = None
    if args.device == BOTH:
        gen, gen2 = both_generated()
        digi_env.check_generated(gen2)
    else:
        gen = (
            dt2_generated()
            if args.device == "dt2"
            else coupled_module().generated("dn2")
        )
    digi_env.check_generated(gen)
    flags = None
    profile = args.profile
    if profile == "current":
        profile = current_profile(args.device, gen, gen2)
        if profile is None:
            raise SystemExit(f"no {args.device} profile")
    if profile:
        profile = str(pathlib.Path(profile).resolve())
        flags = profile_use_flags(profile)
    target = native_target().target_dir(
        "", args.variant or ("pgo-cr-" + args.device if flags else "")
    )
    binary = build_coupled(target, flags, gen, target / "build.log")
    print(binary)
    if profile:
        lines = crate_mismatches(profile_crates(profile), binary_crates(binary))
        print("\n".join(lines) if lines else "crate hashes: ok")


def parse_env(items: list[str]) -> dict[str, str]:
    out = {}
    for item in items:
        key, sep, value = item.partition("=")
        if not sep:
            raise SystemExit(f"--env-*: expected KEY=VALUE, got {item!r}")
        out[key] = value
    return out


def cmd_run(args: argparse.Namespace) -> None:
    """Run the workload once under the exclusive lock; print the gates."""
    gen = generated_dir()
    require_inputs(gen)
    binary = pathlib.Path(args.binary).resolve()
    log = pathlib.Path(args.log).resolve()
    log.parent.mkdir(parents=True, exist_ok=True)
    deps = pathlib.Path(args.deps).resolve() if args.deps else binary.parent
    extra = {"DYLD_LIBRARY_PATH": str(deps), **parse_env(args.env)}
    with benchlock("exclusive", "pgo run"):
        r = run_workload(binary, log, extra)
    print(
        f"elapsed_s={r.elapsed} worker_dsp_ns={r.dsp_ns} frames={r.frames} "
        f"real={r.real} user={r.user} sys={r.sys}"
    )


def cmd_build(args: argparse.Namespace) -> None:
    """Plain release coupled test binary for a generated core (SHARC_GEN_DIR)."""
    gen = pathlib.Path(args.gen).resolve()
    digi_env.check_generated(gen)
    target = (
        pathlib.Path(args.target_dir).resolve()
        if args.target_dir
        else native_target().target_dir("")
    )
    binary = build_tests(target, None, gen, target / "build.log")
    print(binary)


# --- clean: remove old experiment output and unreferenced profiles -------------------------

CLEAN_DAYS = 14
CLEAN_KEEP_BY_KEY = 4
# Run :func:`clean_all` at the end of every ``train``.
AUTO_CLEAN = True
# Directories directly in a device state dir that no command reads back. ``train-N`` is written by train, ``bench-*`` and the others by older versions of this tool
# (``target`` and ``instrument-target`` are old cargo target dirs).
CLEAN_DIR_NAMES = re.compile(
    r"(bench-.*|ab-.*|control-target|raw-.*|train-\d+|target|instrument-target)\Z"
)


def pgo_root() -> pathlib.Path:
    return ROOT / "out" / "native" / "pgo"


@dataclasses.dataclass
class CleanItem:
    kind: str  # experiment, profile or by-key
    group: str  # a name pattern for experiment dirs, else the kind
    paths: list[pathlib.Path]
    size: int


@dataclasses.dataclass
class CleanPlan:
    state: pathlib.Path
    items: list[CleanItem] = dataclasses.field(default_factory=list)
    kept: dict[str, int] = dataclasses.field(default_factory=dict)
    notes: list[str] = dataclasses.field(default_factory=list)

    def keep(self, reason: str, count: int = 1) -> None:
        self.kept[reason] = self.kept.get(reason, 0) + count


def _tree_stats(path: pathlib.Path) -> tuple[float, int]:
    """Newest mtime and disk bytes of PATH (a file, link or tree); links are never followed."""
    seen: set[tuple[int, int]] = set()
    newest = 0.0
    total = 0

    def visit(entry: pathlib.Path) -> None:
        nonlocal newest, total
        try:
            st = entry.lstat()
        except OSError:
            return
        newest = max(newest, st.st_mtime)
        if stat.S_ISLNK(st.st_mode) or (st.st_ino, st.st_dev) in seen:
            return
        seen.add((st.st_ino, st.st_dev))
        total += getattr(st, "st_blocks", 0) * 512 or st.st_size

    visit(path)
    if path.is_dir() and not path.is_symlink():
        for base, dirs, files in os.walk(path, followlinks=False):
            for name in (*dirs, *files):
                visit(pathlib.Path(base) / name)
    return newest, total


def _inside(root: pathlib.Path, directory: pathlib.Path) -> bool:
    real = pathlib.Path(os.path.realpath(directory))
    return real == root or root in real.parents


def _entries(directory: pathlib.Path) -> list[pathlib.Path]:
    try:
        return sorted(directory.iterdir())
    except OSError:
        return []


def _profile_name(record: object) -> str | None:
    try:
        return pathlib.Path(str(record["profdata"]["path"])).name  # type: ignore[index]
    except (KeyError, TypeError):
        return None


def plan_clean(
    state: pathlib.Path,
    days: float,
    now: float | None = None,
    root: pathlib.Path | None = None,
) -> CleanPlan:
    """What :func:`clean_state` would remove from one device state dir.

    Age is the newest mtime anywhere inside a candidate, so anything a running training or
    benchmark touches stays. Profiles named by manifest.json or by a kept by-key entry stay
    (matched by file name: a manifest trained in another lane records that lane's path).
    """
    plan = CleanPlan(state)
    root = pathlib.Path(os.path.realpath(root or pgo_root()))
    cutoff = (time.time() if now is None else now) - days * 86400
    if not _inside(root, state):
        plan.notes.append(f"skipped: {state} resolves outside {root}")
        return plan

    # Experiment output, by name only.
    groups: dict[str, list[CleanItem]] = {}
    for entry in _entries(state):
        if not CLEAN_DIR_NAMES.match(entry.name):
            continue
        if not entry.is_dir():  # a real directory, or a link to one
            continue
        newest, size = _tree_stats(entry)
        if newest >= cutoff:
            plan.keep("young experiment dirs")
            continue
        group = (
            entry.name
            if entry.name.endswith("target")
            else entry.name.split("-")[0] + "-*"
        )
        groups.setdefault(group, []).append(
            CleanItem("experiment", group, [entry], size)
        )
    for group in sorted(groups):
        plan.items.extend(groups[group])

    # Profiles: the manifest and the newest by-key entries name those to keep.
    referenced: dict[str, str] = {}
    manifest_ok = False
    try:
        manifest = json.loads((state / "manifest.json").read_text())
        name = _profile_name(manifest)
        manifest_ok = name is not None
        if name:
            referenced[name] = "manifest"
    except (OSError, ValueError):
        pass
    if not manifest_ok:
        plan.notes.append("manifest.json unreadable: all profiles kept")

    by_key = state / "by-key"
    if by_key.exists() and not _inside(root, by_key):
        plan.notes.append(f"by-key skipped: resolves outside {root}")
    elif by_key.exists():
        valid: list[tuple[float, pathlib.Path, str]] = []
        for entry in _entries(by_key):
            if entry.suffix != ".json" or entry.is_symlink() or not entry.is_file():
                continue
            try:
                name = _profile_name(json.loads(entry.read_text()))
                mtime = entry.stat().st_mtime
            except (OSError, ValueError):
                name = None
            if name is None:
                plan.notes.append(f"corrupt by-key entry left in place: {entry.name}")
                continue
            valid.append((mtime, entry, name))
        valid.sort(key=lambda item: (item[0], item[1].name), reverse=True)
        for rank, (mtime, entry, name) in enumerate(valid):
            if rank < CLEAN_KEEP_BY_KEY or mtime >= cutoff:
                referenced.setdefault(name, "by-key")
                plan.keep("by-key entries")
            else:
                plan.items.append(
                    CleanItem("by-key", "by-key", [entry], entry.stat().st_size)
                )

    profiles = state / "profiles"
    if profiles.exists() and not _inside(root, profiles):
        plan.notes.append(f"profiles skipped: resolves outside {root}")
    elif profiles.exists():
        files: dict[str, list[pathlib.Path]] = {}
        for entry in _entries(profiles):
            if entry.is_symlink() or entry.is_file():
                for suffix in (".profdata.crates.json", ".profdata"):
                    if entry.name.endswith(suffix) and len(entry.name) > len(suffix):
                        base = entry.name[: -len(suffix)] + ".profdata"
                        files.setdefault(base, []).append(entry)
                        break
        for base in sorted(files):
            if base in referenced:
                plan.keep(f"profiles named by {referenced[base]}")
                continue
            if not manifest_ok:
                plan.keep("profiles kept: manifest unreadable")
                continue
            stats = [_tree_stats(path) for path in files[base]]
            if max(newest for newest, _ in stats) >= cutoff:
                plan.keep("young profiles")
                continue
            plan.items.append(
                CleanItem(
                    "profile", "profile", files[base], sum(size for _, size in stats)
                )
            )
    return plan


def apply_clean(plan: CleanPlan, root: pathlib.Path | None = None) -> list[CleanItem]:
    """Delete the items of PLAN; the ones that were removed. A failure leaves that item."""
    root = pathlib.Path(os.path.realpath(root or pgo_root()))
    done = []
    for item in plan.items:
        try:
            for path in item.paths:
                if path.parent not in (
                    plan.state,
                    plan.state / "profiles",
                    plan.state / "by-key",
                ) or not _inside(root, path.parent):
                    raise OSError(f"refusing {path}: outside {root}")
                if path.is_symlink() or not path.is_dir():
                    path.unlink()
                else:
                    shutil.rmtree(path)
            done.append(item)
        except OSError as error:
            plan.notes.append(f"not removed: {item.paths[0].name}: {error}")
    return done


def human_bytes(size: float) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if size < 1000 or unit == "GB":
            return f"{size:.0f} B" if unit == "B" else f"{size:.1f} {unit}"
        size /= 1000
    return ""


def clean_states(root: pathlib.Path | None = None) -> list[pathlib.Path]:
    """Every ``<root>/{dn2,dt2,both}/<triple>`` dir (ROOT: the worktree's experiment state, or the profile store)."""
    root = root or pgo_root()
    return [
        triple
        for device in ("dn2", "dt2", BOTH)
        for triple in _entries(root / device)
        if triple.is_dir() and not triple.is_symlink()
    ]


def summary_line(done: list[CleanItem], dry_run: bool) -> str:
    profiles = sum(1 for item in done if item.kind == "profile")
    experiments = sum(1 for item in done if item.kind == "experiment")
    entries = sum(1 for item in done if item.kind == "by-key")
    freed = sum(item.size for item in done)
    verb = "would remove" if dry_run else "removed"
    extra = f", {entries} by-key entries" if entries else ""
    return (
        f"pgo clean: {verb} {profiles} profiles, {experiments} experiment dirs"
        f"{extra}, freed {human_bytes(freed)}"
    )


def print_plan(plan: CleanPlan) -> None:
    print(f"== {plan.state}")
    by_group: dict[str, list[CleanItem]] = {}
    for item in plan.items:
        by_group.setdefault(item.group, []).append(item)
    if not by_group:
        print("  nothing to remove")
    for group, items in by_group.items():
        names = [item.paths[0].name for item in items]
        more = f" (+{len(names) - 3} more)" if len(names) > 3 else ""
        label = {"profile": "profiles", "by-key": "by-key entries"}.get(group, group)
        print(
            f"  remove {label}: {len(items)}, {human_bytes(sum(i.size for i in items))}; "
            f"first: {', '.join(names[:3])}{more}"
        )
    print(f"  total to free: {human_bytes(sum(item.size for item in plan.items))}")
    for reason in sorted(plan.kept):
        print(f"  kept {reason}: {plan.kept[reason]}")
    for note in plan.notes:
        print(f"  note: {note}")


def clean_all(days: float = CLEAN_DAYS, dry_run: bool = False) -> list[CleanItem]:
    """Clean every device state dir; prints a dry-run report or one summary line."""
    done: list[CleanItem] = []
    roots = (pgo_root(), profile_store_root())
    for root, state in [(r, d) for r in roots for d in clean_states(r)]:
        plan = plan_clean(state, days, root=root)
        if dry_run:
            print_plan(plan)
            done.extend(plan.items)
        else:
            done.extend(apply_clean(plan, root=root))
            for note in plan.notes:
                print(f"pgo clean: {state.parent.name}: {note}")
    print(summary_line(done, dry_run))
    return done


def auto_clean() -> None:
    """The cleanup at the end of a training: never fails it."""
    if not AUTO_CLEAN:
        return
    try:
        clean_all()
    except Exception as error:  # noqa: BLE001
        print(f"pgo clean failed: {error}", file=sys.stderr)


def cmd_clean(args: argparse.Namespace) -> None:
    clean_all(args.days, args.dry_run)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
    train = sub.add_parser(
        "train", help="build instrumented, run the workload, merge a profile"
    )
    train.add_argument("--runs", type=int, default=TRAIN_RUNS)
    train.add_argument(
        "--set-current",
        action="store_true",
        help="from a linked worktree: also overwrite the shared manifest.json (default: by-key only)",
    )
    train.add_argument(
        "--set-current-at-main",
        action="store_true",
        help="act as --set-current only when HEAD is origin/main's commit (mise run perf:pgo)",
    )
    train.add_argument("--device", choices=["dn2", "dt2", BOTH], default="dn2")
    train.add_argument(
        "--force",
        action="store_true",
        help="train even when the profile of this key exists",
    )
    train.add_argument(
        "--variant", help="dt2, both: target-dir variant of the instrumented build"
    )
    train.add_argument(
        "--fixture-dn2",
        help="both: DN2 runtime fixture (default out/fixtures/runtime/dn2)",
    )
    train.add_argument(
        "--fixture-dt2",
        help="both: DT2 runtime fixture (default out/fixtures/runtime/dt2)",
    )
    clean = sub.add_parser(
        "clean",
        help="remove old experiment dirs and unreferenced profiles under out/native/pgo",
    )
    clean.add_argument("--days", type=float, default=CLEAN_DAYS)
    clean.add_argument("--dry-run", action="store_true")
    cb = sub.add_parser(
        "coupled-build", help="build coupled-run (plain, or with --profile)"
    )
    cb.add_argument("--device", choices=["dn2", "dt2", BOTH], default="dt2")
    cb.add_argument("--profile", help="profdata path, or 'current' for the device's")
    cb.add_argument("--variant", help="target-dir variant (default pgo-cr-<device>)")
    verify = sub.add_parser(
        "verify", help="check the profile's crate hashes against the app binary"
    )
    verify.add_argument("--binary", help="default: the launcher's pgo-use app binary")
    verify.add_argument("--device", choices=["dn2", "dt2", BOTH], default="dn2")
    build = sub.add_parser(
        "build", help="plain release workload test binary for a generated core"
    )
    build.add_argument("--gen", required=True, help="generated core directory")
    build.add_argument(
        "--target-dir", help="default: out/native/target/<gen-key> (native_target.py)"
    )
    run = sub.add_parser("run", help="run the workload once (exclusive lock)")
    run.add_argument("binary")
    run.add_argument("--log", required=True)
    run.add_argument("--deps", help="directory with the dylibs (default: the binary's)")
    run.add_argument("--env", action="append", default=[], metavar="KEY=VALUE")
    args = parser.parse_args(argv)
    if args.command == "train":
        args.set_current = decide_set_current(
            args.set_current,
            args.set_current_at_main,
            git_rev("HEAD"),
            git_rev("origin/main"),
        )
    if args.command == "run":
        cmd_run(args)
    elif args.command == "train":
        if args.device == BOTH:
            cmd_train_both(args)
        elif args.device == "dt2":
            cmd_train_dt2(args)
        else:
            cmd_train(args)
    elif args.command == "clean":
        cmd_clean(args)
    elif args.command == "coupled-build":
        cmd_coupled_build(args)
    elif args.command == "build":
        cmd_build(args)
    elif args.command == "verify":
        return cmd_verify(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
