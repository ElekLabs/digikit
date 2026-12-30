"""Build the windowless daemons (`digi-emud`) once, as the Nx target `digi-control:daemons` does.

    uv run python -m tools.devtools.verify_build daemons [--device dt2,dn2] [--env-out FILE]
    uv run python -m tools.devtools.verify_build cores [--device dt2,dn2]
    uv run python -m tools.devtools.verify_build profile-daemon --device ID [--env-out FILE]

Before this, every python-tests process that drove a daemon asked cargo for the binary itself
(tools/control/emu_session.py `daemon_binary`): the first build of a new generated core ran inside a
test file, in parallel with the other files and the other steps. The Nx target `digi-control:daemons` runs
this once, before the targets that use a daemon.

For each device that has its ready inputs it takes the daemon from a content-addressed store,
`<git common dir>/emud-cache/<device>/<key>/` (digi-emud, key.txt, depfile.d, files.txt, engine-files.txt), shared by every worktree of the
clone. The key is `tools/nx/emud-key.mjs key`. On a miss it builds the profile-guided daemon when a PGO
profile exists (`pgo-emud-<device>` variant; the launcher's `pgo-use` is never touched), else the plain daemon;
checks that the key did not change during the build; audits cargo's dependency file against the key; and inserts
the result with one rename. The last 4 used keys per device stay, and every key that
`dist/daemons.json` of any worktree of the clone points at (a restore refreshes the use time). `DIGI_EMUD_<DEV>=<stored digi-emud>` is written
to --env-out (JSON); a stored file is never rewritten, so the test processes run it and ask cargo for nothing.
`emu_session.daemon_binary` takes that variable before anything else.

`daemons` also provides the core library of each device (`DIGI_SHARC_CORE_LIB_<DEV>` in the
--env-out file, and the library key in the daemon test key); a daemon has no static core. `cores` provides the generated SHARC core of each device as a library from the same kind of store
(`sharc-core-cache`, tools/devtools/core_store.py); both use the mechanics of tools/devtools/store.py.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent

from tools import python_env  # noqa: E402
from tools.control import emu_session  # noqa: E402
from tools.devtools import (  # noqa: E402
    benchlock,
    core_store,
    emud_key,
    stablebin,
    store,
    wb_pgo,
)
from tools.emulator import digi_env, native_pgo  # noqa: E402
from tools.patchkit import pk_device  # noqa: E402

FIRMWARE = pk_device.ready_firmware()  # the harness' default firmware per device


def cargo_target_dir(binary: Path) -> Path:
    """The cargo target dir of `<target>[/<triple>]/release/<bin>`."""
    target = binary.parent.parent
    return target.parent if target.name == digi_env.TRIPLE else target


def daemon_pgo(device: str) -> tuple[str | None, str, str]:
    """How the daemon of DEVICE is built: the profile (None: plain by design, see `profile_for_tests`), its state and
    message (the stale warning)."""
    return native_pgo.profile_for_tests(device, daemon=True)


def build_one(device: str, syx: Path) -> tuple[Path, Path]:
    """Build the daemon of DEVICE as `daemons` does: (release binary, cargo target dir)."""
    profile, state, message = daemon_pgo(device)
    native_pgo.report_profile(state, message)
    if profile is None:
        plain = emu_session.daemon_binary(device, syx, pgo=False)
        return plain, cargo_target_dir(plain)
    built = wb_pgo.build_daemon(device)
    return built, cargo_target_dir(built)


def store_root() -> Path:
    """`<git common dir>/emud-cache` (or DIGI_EMUD_STORE, for tests): shared by every worktree of the clone, never committed."""
    return store.store_root("emud-cache", "DIGI_EMUD_STORE")


# The store mechanics (insert by rename, eviction, keys named by worktrees) are in tools/devtools/store.py.
worktree_roots = store.worktree_roots
referenced_keys = store.referenced_keys
evict = store.evict


def daemon_key(device: str) -> str:
    """The store key of the daemon of DEVICE (tools/nx/emud-key.mjs resolves its inputs)."""
    return emud_key.ask("emud-key", ["key", "--device", device])


def daemon_audit(device: str, depfile: Path, target: Path) -> dict:
    """`{missing, control, crates, files, engineFiles}` of the dependency file of the daemon build (see emud-key.mjs `audit`)."""
    args = [
        "audit",
        "--device",
        device,
        "--depfile",
        str(depfile),
        "--target-dir",
        str(target),
        "--daemon",
    ]
    return json.loads(emud_key.ask("emud-key", args))


def ensure_daemon(device: str, syx: Path, root: Path) -> Path:
    """The stored daemon of DEVICE: restored when its key is in ROOT, else built, audited and inserted."""
    key = daemon_key(device)
    device_dir = root / device
    final = device_dir / key
    binary = final / "digi-emud"
    if binary.is_file() and store.mark_used(final):
        print(f"{device} daemon: restored {key[:12]}", flush=True)
        return binary
    built, target = build_one(device, syx)
    after = daemon_key(device)
    if after != key:
        raise emu_session.HarnessError(
            f"the inputs of {device} changed during the build ({key} -> {after})"
        )
    depfile = built.with_suffix(".d")
    if not depfile.is_file():
        raise emu_session.HarnessError(f"cargo wrote no {depfile}")
    try:
        audit = daemon_audit(device, depfile, target)
    except OSError as exc:
        raise emu_session.HarnessError(str(exc)) from exc
    if audit["control"]:
        raise emu_session.HarnessError(
            "the engine build reads control files (the guest must not depend on the plumbing): "
            + ", ".join(audit["control"])
        )
    if audit["crates"]:
        raise emu_session.HarnessError(
            "the crates of the daemon differ from SOURCE_GLOBS (tools/nx/emud-key.mjs): "
            + "; ".join(audit["crates"])
        )
    if missing := audit["missing"]:
        lines = "".join(f"\n  {path}" for path in missing)
        raise emu_session.HarnessError(
            f"{len(missing)} build inputs of {device} are not in the cache key:{lines}"
        )

    daemon_names = audit["files"]

    def fill(tmp: Path) -> None:
        with stablebin.build_lock(target):  # cargo may be rewriting BUILT
            shutil.copyfile(built, tmp / "digi-emud")
        (tmp / "digi-emud").chmod(0o755)
        # the repository files the build read: the daemon part of the key of a device test that does not run patchkit
        (tmp / "files.txt").write_text("".join(f"{n}\n" for n in daemon_names))
        shutil.copyfile(depfile, tmp / "depfile.d")
        # the guest files: the daemon's files that digi-engine reaches (the guest part of the key, `guest-key` of tools/nx/emud-key.mjs)
        (tmp / "engine-files.txt").write_text(
            "".join(f"{n}\n" for n in audit["engineFiles"])
        )

    if store.insert(device_dir, key, "digi-emud", fill):
        print(f"{device} daemon: built {key[:12]}", flush=True)
    else:  # another process inserted this key first
        print(
            f"{device} daemon: restored {key[:12]} (inserted by another process)",
            flush=True,
        )
    evict(device_dir, key, referenced_keys(device_dir, worktree_roots()))
    return binary


CORE_LIB_VAR = core_store.CORE_LIB_VAR


def core_env(devices: list[str]) -> tuple[dict[str, str], dict[str, str]]:
    """Provide the core libraries of DEVICES from the store: the variables `DIGI_SHARC_CORE_LIB_<DEV>` (store paths) that
    make a host load the library, and the store key of each device. A device whose daemon is profile-guided with a fresh
    profile gets the library built with that profile (a store entry of its own key; the header leaves the PGO flags out, so
    either library works with either daemon), else the plain one; `..._PLAIN` then names the plain entry when it is stored,
    so that the eviction pins both. A device whose library cannot be provided is an error."""
    env: dict[str, str] = {}
    keys: dict[str, str] = {}
    root = core_store.store_root()
    for device in devices:
        profile = daemon_pgo(device)[0] if device in FIRMWARE else None
        profdata = Path(str(profile)) if profile else None
        try:
            library = core_store.ensure_core(
                device,
                root,
                resolve=(lambda d=device, p=profdata: core_store.current(d, None, p))
                if profdata
                else None,
            )
        except (core_store.CoreStoreError, OSError, SystemExit) as exc:
            # no static fallback: a host without its core library cannot run the DSP
            reason = " ".join(str(exc).split()) or type(exc).__name__
            raise emu_session.HarnessError(
                f"{device} core library unavailable: {reason}; build with: "
                f"uv run python -m tools.devtools.verify_build cores --device {device}"
            ) from exc
        env[CORE_LIB_VAR.format(device.upper())] = str(library)
        keys[device] = library.parent.name
        if profdata and (plain := core_store.restored_library(device, root)):
            env[CORE_LIB_VAR.format(device.upper()) + "_PLAIN"] = str(plain)
    return env, keys


def write_if_changed(path: Path, text: str) -> None:
    """Write `text` to `path` only when it differs, whole: a reader never sees a truncated file."""
    try:
        if path.read_text() == text:
            return
    except OSError:
        pass
    tmp = path.with_name(f".{path.name}.tmp.{os.getpid()}")
    tmp.write_text(text)
    os.replace(tmp, path)


def stale_key_files(present: list[str], produced: set[str]) -> list[str]:
    """Names of per-device key files in `present` whose device is not in `produced`."""
    keep = {
        f"daemon-{kind}-{d}.key"
        for d in produced
        for kind in ("test", "guest", "build")
    }
    return [n for n in present if n not in keep]


def build_daemons(
    devices: list[str],
) -> tuple[dict[str, str], dict[str, str], dict[str, str]]:
    """Provide the daemons of DEVICES from the store: the paths for downstream consumers (with the core libraries, see
    `core_env`), the key of each device's tests (from the files the build read, see `guest-key` of tools/nx/emud-key.mjs, and the guest key of the
    device's core library: what it computes, not its profile or flags) and the build key of each device (`build-key`: profile, rustc, flags, recipe, and
    the store key of the core library), which only the guard set of device runs follows."""
    env: dict[str, str] = {}
    guest_keys: dict[str, str] = {}
    build_keys: dict[str, str] = {}
    root = store_root()
    for device in devices:
        cell = emu_session.Cell(device, FIRMWARE[device])
        try:
            syx, _ready = emu_session.firmware_inputs(cell)
        except emu_session.HarnessError as exc:
            print(f"SKIP {device}: {exc}", file=sys.stderr, flush=True)
            continue
        binary = ensure_daemon(device, syx, root)
        env[f"DIGI_EMUD_{device.upper()}"] = str(binary)
        core, keys = core_env([device])
        env.update(core)
        guest_keys[device] = emud_key.ask(
            "emud-key",
            [
                "guest-key",
                "--device",
                device,
                "--entry",
                str(binary.parent),
                "--keep",
                device,
                *(
                    ["--core-key", core_store.current(device)[1].guest]
                    if device in keys
                    else []
                ),
            ],
        )
        build_keys[device] = emud_key.ask(
            "emud-key",
            [
                "build-key",
                "--device",
                device,
                *(["--core-key", keys[device]] if device in keys else []),
            ],
        )
    return env, guest_keys, build_keys


def build_profile_daemon(device: str) -> Path:
    """The daemon of DEVICE with the `sharc-profile` feature (`sharc.profile`, `sharc.tier_report` counting), built by the daemon
    launcher (`native_emu --daemon --sharc-profile`) into its own cargo target dir. It is not in the store: it is for
    `mise run module:cost`, not for tests. The core library comes with it in `--env-out` (`DIGI_SHARC_CORE_LIB_<DEV>`)."""
    syx, _ready = emu_session.firmware_inputs(
        emu_session.Cell(device, FIRMWARE[device])
    )
    # shared like every build (a nested shared hold, e.g. under the Nx launcher, passes through)
    with benchlock.hold("shared", f"verify_build profile-daemon {device}"):
        done = subprocess.run(
            [
                sys.executable,
                "-m",
                "tools.emulator.native_emu",
                "--daemon",
                "--sharc-profile",
                "--build-only",
                str(syx),
            ],
            cwd=ROOT,
            env=python_env(),
            capture_output=True,
            text=True,
        )
    lines = [ln for ln in done.stdout.splitlines() if ln.strip()]
    if done.returncode or not lines or not Path(lines[-1]).is_file():
        tail = "\n".join((done.stderr or done.stdout).strip().splitlines()[-12:])
        raise emu_session.HarnessError(
            f"cannot build the sharc-profile daemon of {device}:\n{tail}"
        )
    return Path(lines[-1])


def build_cores(
    devices: list[str], env_out: Path | None = None, pgo: bool = False
) -> int:
    """`verify_build cores`: the core libraries of DEVICES from the store (tools/devtools/core_store.py). With PGO the
    library of a device with a fresh profile (`native_pgo` status ok or stale) is the one built with it."""
    try:
        env: dict[str, str] = {}
        profiles = native_pgo.fresh_profiles(devices) if pgo else {}
        for device in devices:
            # standalone: every library is built, whatever the daemon build of the device is
            root = core_store.store_root()
            profile = profiles.get(device)
            library = core_store.ensure_core(
                device,
                root,
                resolve=(lambda d=device, p=profile: core_store.current(d, None, p))
                if profile
                else None,
            )
            env[CORE_LIB_VAR.format(device.upper())] = str(library)
            print(f"{device} core: {library}", flush=True)
    except (core_store.CoreStoreError, OSError, SystemExit) as exc:
        print(f"verify_build: {exc}", file=sys.stderr)
        return 1
    if env_out:
        env_out.write_text(json.dumps(env, indent=2) + "\n")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("what", choices=["daemons", "cores", "profile-daemon"])
    ap.add_argument(
        "--device", default="dt2,dn2", help="comma-separated (default: dt2,dn2)"
    )
    ap.add_argument(
        "--pgo",
        action="store_true",
        help="cores: the library of a device with a fresh PGO profile is built with it (store entry of its own key)",
    )
    ap.add_argument(
        "--env-out",
        type=Path,
        help="write the pinned DIGI_EMUD_<DEV> and DIGI_SHARC_CORE_LIB_<DEV> variables here (JSON)",
    )
    args = ap.parse_args(argv)
    devices = [d for d in args.device.split(",") if d]
    if args.what == "cores":
        return build_cores(devices, args.env_out, args.pgo)
    unknown = sorted(set(devices) - set(FIRMWARE))
    if unknown:
        ap.error(f"unknown devices: {', '.join(unknown)}")
    if args.what == "profile-daemon":
        try:
            built: dict[str, str] = {}
            for d in devices:
                built[f"DIGI_EMUD_{d.upper()}"] = str(build_profile_daemon(d))
                # the daemon holds no core: the library of the store that matches this checkout (as `daemons` provides it)
                built.update(core_env([d])[0])
        except emu_session.HarnessError as exc:
            print(f"verify_build: {exc}", file=sys.stderr)
            return 1
        for name, path in built.items():
            print(f"{name}={path}", flush=True)
        if args.env_out:
            args.env_out.write_text(json.dumps(built, indent=2) + "\n")
        return 0
    try:
        env, guest_keys, build_keys = build_daemons(devices)
    except emu_session.HarnessError as exc:
        print(f"verify_build: {exc}", file=sys.stderr)
        return 1
    if not env:
        print(
            "verify_build: no daemon built (missing stock firmware or ready inputs, see SKIP lines above); "
            "build ready inputs with mise run emu:ready -- <device>",
            file=sys.stderr,
        )
        return 1
    if args.env_out:
        write_if_changed(args.env_out, json.dumps(env, indent=2) + "\n")
        # dist/bytes/daemon-test-<device>.key, the key only: the device tasks of a merge key hash the file of their own device instead
        # of the daemon path, which moves with every patchkit edit. daemon-guest-<device>.key holds the same key (read by the snapshot
        # store, tools/nx/device-inputs.mjs hashes the other). dist/bytes/daemon-test.key lists the keys of all devices, one `device key` line each.
        key_file = args.env_out.parent / "bytes" / "daemon-test.key"
        key_file.parent.mkdir(parents=True, exist_ok=True)
        write_if_changed(
            key_file, "".join(f"{d} {k}\n" for d, k in sorted(guest_keys.items()))
        )
        present = [
            f.name
            for pattern in (
                "daemon-test-*.key",
                "daemon-guest-*.key",
                "daemon-build-*.key",
            )
            for f in key_file.parent.glob(pattern)
        ]
        for name in stale_key_files(present, set(guest_keys)):
            (key_file.parent / name).unlink(missing_ok=True)
        for d, k in guest_keys.items():
            write_if_changed(key_file.parent / f"daemon-test-{d}.key", f"{k}\n")
            write_if_changed(key_file.parent / f"daemon-guest-{d}.key", f"{k}\n")
        # the build key: profile, rustc, flags and recipe, which the guest key leaves out; only the guard set of device runs lists it as an input
        for d, k in build_keys.items():
            write_if_changed(key_file.parent / f"daemon-build-{d}.key", f"{k}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
