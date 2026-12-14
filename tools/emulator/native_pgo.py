#!/usr/bin/env python3
"""Profile-guided optimisation of the native hosts: what the Python launchers ask of it.

The key, the store of trained profiles, the policy that picks a profile for a build and the training are TypeScript
(`wb pgo`, tools/devtools/pgo/; this module asks it through tools/devtools/wb_pgo.py). Trained profiles live in one store shared by every
worktree of the clone, ``<git common dir>/pgo-profiles/<device>/<host-triple>/``; experiment output (train logs, hash cache, old bench-*
and ab-* dirs) stays under ``out/native/pgo/<device>/<host-triple>/`` of the worktree (ignored by git), and `wb pgo train` clears the old part.

The hosts (app, ``coupled-run``, ``digi-emud``) hold no generated core: each device's core is a library that the host loads from the
core store (``DIGI_SHARC_CORE_LIB_<DEV>``). A profile covers the host and the libraries of its training target (``profile_devices``:
``dn2`` the DN2 library, ``dt2`` the DT2 one, ``both`` both); a profile-guided library is a store entry whose key holds the profile content
(``core_store.build_plan(profdata=...)``, ``verify_build cores --pgo``).

Cargo target dirs come from tools/emulator/native_target.py. Host builds use the no-core dir (``out/native/target/nogen``): the plain
release build in the dir itself, the profile builds in ``pgo-use/`` and ``pgo-use-<device>/`` below it.

Commands: ``verify`` (the profile's crate hashes against a built app) and ``coupled-build``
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
import subprocess
import sys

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


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest="command", required=True)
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
    if args.command == "coupled-build":
        cmd_coupled_build(args)
    elif args.command == "verify":
        return cmd_verify(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
