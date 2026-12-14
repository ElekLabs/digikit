#!/usr/bin/env python3
"""Profile-guided optimisation of the native hosts: what the Python launchers ask of it.

The key, the store of trained profiles, the policy that picks a profile for a build and the training are TypeScript
(`wb pgo`, tools/devtools/pgo/; this module asks it through tools/devtools/wb_pgo.py). Trained profiles live in one store shared by every
worktree of the clone, ``<git common dir>/pgo-profiles/<device>/<host-triple>/``; experiment output (train logs, hash cache, old bench-*
and ab-* dirs) stays under ``out/native/pgo/<device>/<host-triple>/`` of the worktree (ignored by git), and ``clean`` removes the old part.

The hosts (app, ``coupled-run``, ``digi-emud``) hold no generated core: each device's core is a library that the host loads from the
core store (``DIGI_SHARC_CORE_LIB_<DEV>``). A profile covers the host and the libraries of its training target (``profile_devices``:
``dn2`` the DN2 library, ``dt2`` the DT2 one, ``both`` both); a profile-guided library is a store entry whose key holds the profile content
(``core_store.build_plan(profdata=...)``, ``verify_build cores --pgo``).

Cargo target dirs come from tools/emulator/native_target.py. Host builds use the no-core dir (``out/native/target/nogen``): the plain
release build in the dir itself, the profile builds in ``pgo-use/`` and ``pgo-use-<device>/`` below it.

Commands: ``clean [--dry-run] [--days N]``, ``verify`` (the profile's crate hashes against a built app) and ``coupled-build``
(``coupled-run`` plain or with a profile). Training is `wb pgo train` (`mise run perf:pgo`).

The toolchain must be the rustup one pinned in mise.toml: a Homebrew rustc has the same version string but different LLVM, and cannot
read these profiles.
"""

from __future__ import annotations

import argparse
import contextlib
import dataclasses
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


PROFILE_STORE_NAME = "pgo-profiles"


def profile_store_root() -> pathlib.Path:
    """The one store of trained profiles for every worktree of the clone: ``<git common dir>/pgo-profiles``
    (``DIGI_PGO_PROFILE_STORE`` moves it, tests only; tools/devtools/pgo/profile-store.mjs is its owner)."""
    return store.store_root(PROFILE_STORE_NAME, "DIGI_PGO_PROFILE_STORE")


def coupled_module():
    from tools.emulator import coupled as module

    return module


def dt2_generated() -> pathlib.Path:
    """The DT2 core of `coupled-build` (see :func:`device_generated`)."""
    return device_generated("dt2")


def llvm_profdata() -> pathlib.Path:
    return toolchain_dir() / "lib" / "rustlib" / TRIPLE / "bin" / "llvm-profdata"


def generated_dir(
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> pathlib.Path:
    return digi_env.generated_dir(environ)


def device_generated(
    device: str, environ: dict[str, str] | os._Environ[str] | None = None
) -> pathlib.Path:
    """The generated core a profile of DEVICE is keyed with: the one resolution of training, lookup and `coupled-build`
    (`wb pgo cores`, tools/devtools/pgo/generated-cores.mjs, is the one owner). both: its DN2 core. Raises SystemExit
    with the fix when no core is known."""
    return wb_pgo.cores(device, environ)[0]


def both_generated(
    environ: dict[str, str] | os._Environ[str] | None = None,
) -> tuple[pathlib.Path, pathlib.Path]:
    """The cores of the profile of device ``both``: (DN2 core, DT2 core). Raises SystemExit when one is missing."""
    gen, gen2 = wb_pgo.cores(BOTH, environ)
    assert gen2 is not None
    return gen, gen2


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
    """The launcher's view of the profile: (state, detail), from `wb pgo resolve` (the policy is tools/devtools/pgo/profile-resolver.mjs).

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


# --- both: the two-core build, instrumented coupled-run -------------------------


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


# --- clean: remove old experiment output and unreferenced profiles -------------------------

CLEAN_DAYS = 14
CLEAN_KEEP_BY_KEY = 4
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


def cmd_clean(args: argparse.Namespace) -> None:
    clean_all(args.days, args.dry_run)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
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
    args = parser.parse_args(argv)
    if args.command == "clean":
        cmd_clean(args)
    elif args.command == "coupled-build":
        cmd_coupled_build(args)
    elif args.command == "verify":
        return cmd_verify(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
