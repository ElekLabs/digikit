"""The core library store: the generated SHARC core of a device as a library, built once per key.

    uv run python -m tools.devtools.verify_build cores [--device dn2,dt2]

The store is `<git common dir>/sharc-core-cache/<image>/<key>/` (the library, `key.txt`, `header.json`),
shared by every worktree of the clone (the mechanics are in tools/devtools/store.py; `DIGI_SHARC_CORE_STORE`
moves it, tests only). The image is the device id of the generated core (`dn2`, `dt2`). An entry is a hit only
with all three files.

Key and build come from one source: `build_plan` returns the exact argv and environment of the cargo call, and
`key_inputs` hands that plan to `tools/nx/core-key.mjs`, the one owner of the key: it hashes the parts of the plan that
change the library (the argv without the target dir, the rustc flag variables after `digi_env.rust_env` and the PGO flags,
the cargo profile variables), the core sources, every generated file, the PGO profile content, and `rustc -vV`; cargo
metadata supplies the resolution when it can prove the core depends only on the local crates already covered by the key,
else the whole workspace lockfile remains an input. The tooling scripts are not in the key: what they decide (argv,
environment, flags, target) is in the plan. The key is known before the first build, so a lookup does not compile anything.
After a build, `build_core` audits cargo's dependency file against the key (`tools/nx/core-key.mjs audit`): a file the build
read that the key does not cover fails the build and nothing is stored. Add the path to CORE_SOURCE_GLOBS in core-key.mjs.

The last 4 used keys per image stay, plus every key that `dist/daemons.json` of any worktree names and every
entry used within the last hour. The build is `build_core`.
"""

from __future__ import annotations

import ctypes
import json
import os
import re
import shutil
import subprocess
import sys
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent

from tools.devtools import emud_key, store  # noqa: E402

CRATE = "packages/emulator/sharc-core-lib"
CRATE_NAME = "sharc-core-lib"
LIB_STEM = "sharc_core_lib"
PROFILE = "release"
FEATURES: tuple[str, ...] = ()
STORE_NAME = "sharc-core-cache"
INSTRUMENT_STORE_NAME = "sharc-core-pgo-instrument"


class CoreStoreError(RuntimeError):
    pass


@dataclass
class Plan:
    """The cargo call that builds the library: argv, environment, the library it writes, the gen dir, the PGO profile."""

    argv: list[str]
    env: dict[str, str]
    library: Path
    gen: Path
    profdata: Path | None
    target: Path | None = (
        None  # the cargo target dir (the audit allows the files under it)
    )
    instrument: Path | None = (
        None  # the `-Cprofile-generate` directory of an instrumented build
    )


def lib_name() -> str:
    """The file name of the library on this host."""
    suffix = {"darwin": ".dylib", "win32": ".dll"}.get(sys.platform, ".so")
    return ("" if os.name == "nt" else "lib") + LIB_STEM + suffix


def store_root() -> Path:
    return store.store_root(STORE_NAME, "DIGI_SHARC_CORE_STORE")


def instrument_store_root() -> Path:
    """The store of the instrumented libraries of a PGO training (`instrumented`)."""
    return store.store_root(INSTRUMENT_STORE_NAME, "DIGI_SHARC_PGO_INSTRUMENT_STORE")


def absolute(value: str) -> Path:
    path = Path(value)
    return path if path.is_absolute() else ROOT / path


def device_gen(device: str, environ: Mapping[str, str] | None = None) -> Path:
    """The generated core of DEVICE, whose image must start with `<dev>-` (the `IMAGE` const of its `image.rs`).

    SHARC_GEN_DIR_<DEV> wins and is refused with a message when it is another device's core. The generic SHARC_GEN_DIR is
    used only when its image is this device's; otherwise it is ignored. Else `out/native/<dev>-audio/gen`."""
    environ = os.environ if environ is None else environ
    own = environ.get(f"SHARC_GEN_DIR_{device.upper()}")
    if own:
        gen = absolute(own)
        if not gen_is(gen, device):
            raise CoreStoreError(
                f"SHARC_GEN_DIR_{device.upper()}={own} is not a {device.upper()} core (image {gen_image_or_none(gen)})"
            )
        return gen
    generic = environ.get("SHARC_GEN_DIR")
    if generic and gen_is(absolute(generic), device):
        return absolute(generic)
    return ROOT / "out" / "native" / f"{device}-audio" / "gen"


def gen_image_or_none(gen: Path) -> str | None:
    try:
        return gen_image(gen)
    except CoreStoreError:
        return None


def gen_is(gen: Path, device: str) -> bool:
    image = gen_image_or_none(gen)
    return image is not None and image.startswith(f"{device}-")


def build_plan(
    device: str,
    environ: Mapping[str, str] | None = None,
    gen: Path | None = None,
    profdata: Path | None = None,
    instrument: Path | None = None,
) -> Plan:
    """The one description of the build of DEVICE: `key_inputs` hashes it and `build_core` runs it.

    The command is the documented one (packages/emulator/README.md "Core libraries"): `cargo build --release --locked -p
    sharc-core-lib` with SHARC_GEN_DIR set, in the target dir of that core (as tools/nx/rust-env.mjs --gen picks it, so the
    compiled `sharc-gen` of the host builds is reused). A plain build has no PGO flags (the header leaves the PGO flags
    out, so a PGO host accepts it and the other way round). With PROFDATA the library is built with `-Cprofile-use=PROFDATA`
    (a store entry: the profile content is part of its key); with INSTRUMENT (a directory for `.profraw` files) it is built
    with `-Cprofile-generate=INSTRUMENT` for a training run (stored in the instrument store, `instrument_store_root`). Both use `--target <triple>`, so the flags skip
    build scripts, and a target dir of their own. GEN overrides the device's generated core (the launcher knows it)."""
    from tools.emulator import digi_env, native_pgo, native_target

    environ = os.environ if environ is None else environ
    gen = device_gen(device, environ) if gen is None else gen
    flags = None
    variant = ""
    if profdata is not None:
        flags, variant = native_pgo.profile_use_flags(str(profdata)), "pgo-lib-use"
    elif instrument is not None:
        flags, variant = f"-Cprofile-generate={instrument}", "pgo-lib-instrument"
    target = Path(native_target.target_dir(gen, variant))
    env = {**digi_env.rust_env(environ), "SHARC_GEN_DIR": str(gen)}
    if flags:
        env.pop("CARGO_ENCODED_RUSTFLAGS", None)
        env["RUSTFLAGS"] = flags
    argv = [
        "rustup", "run", digi_env.TOOLCHAIN, "cargo", "build",
        f"--{PROFILE}", "--locked", "-p", CRATE_NAME,
        *(["--target", digi_env.TRIPLE] if flags else []),
        "--target-dir", str(target),
    ]  # fmt: skip
    if FEATURES:
        argv += ["--features", ",".join(FEATURES)]
    built = target / digi_env.TRIPLE if flags else target
    return Plan(
        argv, env, built / PROFILE / lib_name(), gen, profdata, target, instrument
    )


@dataclass(frozen=True)
class Keyed:
    """What `tools/nx/core-key.mjs key` answers for a plan: the store KEY, the key LEGACY of an entry from before the Cargo.lock
    projection (None when the plan is keyed by Cargo.lock already), the FLAGS the key covers, and the SPEC the key was asked with."""

    key: str
    legacy: str | None
    flags: dict[str, str]
    spec: dict[str, object]
    guest: str = ""  # the key of what the library computes, without profile, rustc and flags (core-key.mjs `coreGuestKey`)


def key_inputs(plan: Plan, triple: str, rustc: str, root: Path = ROOT) -> Keyed:
    """Ask the key of PLAN (core-key.mjs): the cargo call, its generated core, the profile or instrumentation directory, TRIPLE and RUSTC."""
    spec: dict[str, object] = {
        "root": str(root),
        "argv": plan.argv,
        "env": plan.env,
        "gen": str(plan.gen),
        "profdata": str(plan.profdata) if plan.profdata else None,
        "instrument": str(plan.instrument) if plan.instrument else None,
        "triple": triple,
        "rustc": rustc,
    }
    try:
        answer = json.loads(emud_key.ask("core-key", ["key"], spec))
    except OSError as error:
        raise CoreStoreError(str(error)) from error
    return Keyed(
        answer["key"], answer["legacy"], answer["flags"], spec, answer["guest"]
    )


def legacy_library(group: Path, keyed: Keyed) -> Path | None:
    """Adopt a pre-projection entry only for an exact match of the old inputs."""
    if keyed.legacy is None:
        return None
    entry = group / keyed.legacy
    return entry / lib_name() if whole(entry) else None


def current(
    device: str, gen: Path | None = None, profdata: Path | None = None
) -> tuple[Plan, Keyed]:
    from tools.emulator import digi_env

    plan = build_plan(device, gen=gen, profdata=profdata)
    return plan, key_inputs(plan, digi_env.TRIPLE, digi_env.rustc_version())


def core_key(device: str, profdata: Path | None = None) -> str:
    return current(device, profdata=profdata)[1].key


def build_core(plan: Plan, inputs: Keyed, log: Path | None = None) -> Path:
    """Run PLAN's cargo call, audit the dependency file against the key; the built file (cargo's own path, never stored).
    With LOG the output of cargo goes to that file, and a failure carries its last 30 lines."""
    if not (ROOT / CRATE / "Cargo.toml").is_file():
        raise CoreStoreError(
            f"the crate {CRATE} does not exist yet; the build would be: {' '.join(plan.argv)}"
        )
    from tools.devtools import benchlock
    from tools.emulator import digi_env

    digi_env.check_generated(
        plan.gen
    )  # refuses a stale generated core, as tools/nx/rust-env.mjs --gen does
    if log is not None:
        log.parent.mkdir(parents=True, exist_ok=True)
        with benchlock.hold("shared", "sharc core library"), log.open("w") as handle:
            done = subprocess.run(
                plan.argv,
                cwd=ROOT,
                env=plan.env,
                check=False,
                stdout=handle,
                stderr=subprocess.STDOUT,
            )
    else:
        with benchlock.hold("shared", "sharc core library"):
            done = subprocess.run(plan.argv, cwd=ROOT, env=plan.env, check=False)
    if done.returncode != 0 or not plan.library.is_file():
        tail = ""
        if log is not None:
            tail = "\n" + "".join(log.read_text().splitlines(keepends=True)[-30:])
        raise CoreStoreError(
            f"building the core library failed ({done.returncode}): {' '.join(plan.argv)}{tail}"
        )
    depfile = plan.library.with_suffix(".d")
    if not depfile.is_file():
        raise CoreStoreError(f"cargo wrote no {depfile}")
    target = plan.target or plan.library.parent.parent
    try:
        missing = json.loads(
            emud_key.ask(
                "core-key",
                ["audit", "--depfile", str(depfile), "--target-dir", str(target)],
                inputs.spec,
            )
        )
    except OSError as error:
        raise CoreStoreError(str(error)) from error
    if missing:
        lines = "".join(f"\n  {p}" for p in missing)
        raise CoreStoreError(
            f"{len(missing)} build inputs of the core library are not in the cache key:{lines}"
        )
    return plan.library


def read_header(library: Path) -> tuple[dict[str, object] | None, str | None]:
    """The header of a built library and the image name, as the JSON of its `sharc_core_header_json` symbol: (header, None),
    or (None, the reason) for a library without the symbol (an older build) or one that cannot be loaded."""
    try:
        lib = ctypes.CDLL(str(library))
    except OSError as exc:
        return None, f"cannot load {library}: {exc}"
    try:
        function = lib.sharc_core_header_json
    except AttributeError:
        return (
            None,
            "the library has no sharc_core_header_json symbol (built from older sources)",
        )
    function.restype = ctypes.c_char_p
    try:
        return json.loads((function() or b"").decode()), None
    except ValueError as exc:
        return None, f"sharc_core_header_json is not JSON: {exc}"


def gen_image(gen: Path) -> str:
    """The DSP image name of a generated core: the `IMAGE` const of its `image.rs` (`GenCore.image` of the library)."""
    try:
        text = (gen / "image.rs").read_text()
    except OSError as exc:
        raise CoreStoreError(f"{gen}: no image.rs: {exc}") from exc
    found = re.search(r'pub const IMAGE: &str = "([^"]*)"', text)
    if not found:
        raise CoreStoreError(f"{gen}/image.rs has no IMAGE const")
    return found[1]


def whole(entry: Path) -> bool:
    """An entry is usable only with its library, `key.txt` and `header.json`."""
    return all((entry / n).is_file() for n in (lib_name(), "key.txt", "header.json"))


def ensure_core(
    device: str,
    root: Path,
    *,
    resolve: Callable[[], tuple[Plan, Keyed]] | None = None,
    build: Callable[[Plan, Keyed], Path] = build_core,
    header: Callable[[Path], tuple[dict[str, object] | None, str | None]] = read_header,
    worktrees: list[Path] | None = None,
) -> Path:
    """The stored library of DEVICE: restored when its key is in ROOT, else built and inserted.

    RESOLVE and BUILD are the seams of the tests (a stand-in artifact); WORKTREES lists the trees whose
    `dist/daemons.json` pin keys against eviction (default: every worktree of the clone)."""
    resolve = resolve or (lambda: current(device))
    plan, inputs = resolve()
    key = inputs.key
    group = root / device
    final = group / key
    kind = " (profile-guided)" if plan.profdata else ""
    if whole(final) and store.mark_used(final):
        print(f"{device} core: restored {key[:12]}{kind}", flush=True)
        return final / lib_name()
    if final.exists():  # a partial entry: not a hit
        store.remove(final)
    legacy = legacy_library(group, inputs)
    if legacy is not None and not store.mark_used(legacy.parent):
        legacy = None
    built = legacy or build(plan, inputs)
    if resolve()[1].key != key:
        raise CoreStoreError(f"the inputs of {device} changed during the build")

    def fill(tmp: Path) -> None:
        shutil.copyfile(built, tmp / lib_name())
        (tmp / lib_name()).chmod(0o755)
        read, reason = header(tmp / lib_name())
        record = {
            "device": device,
            "image": gen_image(plan.gen),
            "key": key,
            "pgo": plan.profdata is not None,
            "build_flags": inputs.flags,
            "header": read,
            **({"header_unavailable": reason} if read is None else {}),
        }
        (tmp / "header.json").write_text(json.dumps(record, indent=1) + "\n")

    if store.insert(group, key, "header.json", fill):
        status = "restored" if legacy else "built"
        print(f"{device} core: {status} {key[:12]}{kind}", flush=True)
    else:
        print(
            f"{device} core: restored {key[:12]} (inserted by another process)",
            flush=True,
        )
    trees = store.worktree_roots() if worktrees is None else worktrees
    for gone in store.evict(group, key, store.referenced_keys(group, trees)):
        print(f"{device} core: evicted {gone[:12]}", flush=True)
    return final / lib_name()


CORE_LIB_VAR = "DIGI_SHARC_CORE_LIB_{}"


def library_env(
    devices: Mapping[str, Path | None] | list[str],
    root: Path | None = None,
    environ: Mapping[str, str] | None = None,
    profiles: Mapping[str, Path] | None = None,
) -> dict[str, str]:
    """`DIGI_SHARC_CORE_LIB_<DEV>` for DEVICES (`dn2`, `dt2`) from the store: a miss builds the library. A host holds no
    generated core, so every launcher of a coupled run calls this. DEVICES is a list, or a map from a device to the generated
    core to build from (None: the device's own, see `device_gen`). A variable already set in ENVIRON (default: the process
    environment) wins and nothing is built for that device. PROFILES maps a device to a PGO profile: its library is then the
    one built with `-Cprofile-use=<profile>` (a store entry of its own key); a device without one gets the plain library.
    A library that cannot be built raises CoreStoreError with the build command in the message."""
    environ = os.environ if environ is None else environ
    wanted = dict.fromkeys(devices) if isinstance(devices, list) else dict(devices)
    root = store_root() if root is None else root
    env: dict[str, str] = {}
    for device, gen in wanted.items():
        var = CORE_LIB_VAR.format(device.upper())
        if environ.get(var):
            continue
        profile = (profiles or {}).get(device)
        try:
            library = ensure_core(
                device,
                root,
                resolve=(lambda d=device, g=gen, p=profile: current(d, g, p))
                if gen or profile
                else None,
            )
        except (CoreStoreError, OSError, SystemExit) as exc:
            reason = " ".join(str(exc).split()) or type(exc).__name__
            raise CoreStoreError(
                f"{device} core library unavailable: {reason}; build with: "
                f"uv run python -m tools.devtools.verify_build cores --device {device}"
            ) from exc
        env[var] = str(library)
    return env


def restored_library(
    device: str, root: Path | None = None, profdata: Path | None = None
) -> Path | None:
    """The stored library of DEVICE for the current inputs (and PROFDATA: the PGO one), or None: restore only, nothing is
    built."""
    try:
        _, inputs = current(device, profdata=profdata)
        group = (store_root() if root is None else root) / device
        entry = group / inputs.key
        return entry / lib_name() if whole(entry) else legacy_library(group, inputs)
    except (CoreStoreError, OSError, SystemExit):
        return None


def instrument_raw_dir(gen: Path) -> Path:
    """The fixed `-Cprofile-generate=` directory of an instrumented library: one per library target dir, never cleared and never
    read. A training names its own output through LLVM_PROFILE_FILE, which wins over this path, so the flag is identical in every
    training and cargo keeps the compiled library."""
    from tools.emulator import native_target

    return native_target.target_dir(gen, "pgo-lib-instrument") / "profraw"


def instrumented(device: str, gen: Path, log: Path) -> Path:
    """DEVICE's core library built with `-Cprofile-generate` (see `instrument_raw_dir`): restored from the instrument store when its
    key is there, else built once and inserted. A training run loads it through DIGI_SHARC_CORE_LIB_<DEV>; the profile then holds
    the counters of the DSP hot loop. The build log goes to LOG."""
    import functools

    from tools.emulator import digi_env

    digi_env.check_generated(gen)

    def resolve():
        plan = build_plan(device, gen=gen, instrument=instrument_raw_dir(gen))
        return plan, key_inputs(plan, digi_env.TRIPLE, digi_env.rustc_version())

    try:
        return ensure_core(
            device,
            instrument_store_root(),
            resolve=resolve,
            build=functools.partial(build_core, log=log),
            worktrees=[],  # no pins in this store; `store.evict` keeps the last KEEP keys
        )
    except CoreStoreError as exc:
        raise SystemExit(
            f"instrumented {device} core library failed (see {log}): {exc}"
        ) from exc


def main(argv: list[str] | None = None) -> int:
    """`core_store key --device dn2`: the store key of the library of a device (what `verify_build cores` would store it
    under), for the Nx inputs of the coupled-run targets (tools/nx/coupled-inputs.mjs). Prints `none` when the key cannot be
    computed (no generated core). `core_store instrument --device dn2 --gen DIR --log FILE`: the path of the instrumented
    library of a PGO training (`wb pgo train`), built when the instrument store has none for the key."""
    import argparse

    ap = argparse.ArgumentParser(description=(main.__doc__ or "").splitlines()[0])
    ap.add_argument("what", choices=["key", "instrument"])
    ap.add_argument("--device", required=True)
    ap.add_argument("--gen", type=Path)
    ap.add_argument("--log", type=Path)
    args = ap.parse_args(argv)
    if args.what == "instrument":
        if not args.gen or not args.log:
            ap.error("instrument needs --gen and --log")
        args.log.parent.mkdir(parents=True, exist_ok=True)
        print(instrumented(args.device, args.gen, args.log))
        return 0
    try:
        print(core_key(args.device))
    except (CoreStoreError, OSError, SystemExit):
        print("none")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
