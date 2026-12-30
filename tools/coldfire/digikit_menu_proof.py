#!/usr/bin/env python3
"""The stock menus on an image with core/ui (which carries the hook that adds SETTINGS > DIGIKIT; findings 25 and 28): the stock save, load and format scripts, stock image against patched image.

    uv run python -m tools.coldfire.digikit_menu_proof run [--image dt2-1.16] [--jobs N] [--regress] [--stack-stock]

`--regress` runs the stock menu scripts of finding 25 on both images and wants equal frames and card writes; `--stack-stock` measures the UI task's stack under them. The menu itself is checked by the
host stories, the host tests (`dkmenu-host`) and the device tests of runtime/apps/digikit-menu/tests. `Plan` is shared with the health proof.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

from tools import python_env
from tools.coldfire import arena_safety
from tools.firmware import device as device_files

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "out" / "runs" / "lanes" / "r1-run"
CARDS = ROOT / "out" / "runs" / "lanes" / "r1-card"

DEVICE = {
    "dt2-1.16": ("dt2", "Digitakt_II_OS1.16.syx"),
    "dt2-1.17": ("dt2", "Digitakt_II_OS1.17.syx"),
    "dn2-1.11": ("dn2", "Digitone_II_OS1.11.syx"),
    "dn2-1.12": ("dn2", "Digitone_II_OS1.12.syx"),
}
REGRESS_SCRIPTS = [
    "save_project", "save_quick", "load_project", "new_project", "manage_delete", "manage_rename", "format_pool",
    "os_update", "check_filesystem", "pattern_temp",
]  # fmt: skip


def _has_path_fs(image: str) -> bool:
    """True when the device of `image` has a folder filesystem on its card (the stock `check_filesystem` script runs there)."""
    return device_files.by_image(image).capabilities.get("card") == "path-fs"


def sh(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    r = subprocess.run(
        cmd, cwd=ROOT, env=python_env(), capture_output=True, text=True, **kw
    )
    if r.returncode:
        raise SystemExit(
            "command failed: %s\n%s%s"
            % (" ".join(cmd), r.stdout[-2000:], r.stderr[-2000:])
        )
    return r


def patch(
    image: str, modules: list[str], name: str
) -> tuple[pathlib.Path, pathlib.Path]:
    _, fw = DEVICE[image]
    syx = ROOT / "out" / "patch" / f"{name}.syx"
    sh(
        ["uv", "run", "python", "-m", "tools.patchkit.patchkit", "patch", "--firmware",
         f"firmware/{fw}", "--modules", ",".join(modules), "-o", str(syx.relative_to(ROOT))]
    )  # fmt: skip
    return syx, syx.with_suffix(".plan.json")


def make_card(image: str) -> pathlib.Path:
    """A card with digikit/modules/{bad-import,bad-sha,dyn-demo}.dkm and digikit/readme.txt (not a module)."""
    import tempfile

    from tools.patchkit import pk_dkrt

    dev, fw = DEVICE[image]
    folder = CARDS / dev
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "digikit" / "modules").mkdir(parents=True)
    tools = pk_dkrt.Tools()
    pk_dkrt.pack(
        tools, "test/dyn-demo", folder / "digikit" / "modules" / "dyn-demo.dkm"
    )
    with tempfile.TemporaryDirectory(prefix="dkmenu-") as work:
        pk_dkrt.broken_variants(
            pathlib.Path(work), tools, "test/dyn-demo", folder / "digikit"
        )
    good = (folder / "digikit" / "modules" / "dyn-demo.dkm").read_bytes()
    other = (
        2 if dev == "dt2" else 1
    )  # the other device's id (dkrt-sdk DEVICE_DT2 = 1, DEVICE_DN2 = 2)
    (folder / "digikit" / "modules" / "foreign.dkm").write_bytes(
        forge(good, device=other)
    )
    (folder / "digikit" / "modules" / "future.dkm").write_bytes(
        forge(good, runtime_major=99)
    )
    (folder / "digikit" / "readme.txt").write_bytes(b"readme")
    img = CARDS / f"{dev}.img"
    img.unlink(missing_ok=True)
    sh(
        ["cargo", "run", "--release", "--locked", "--offline", "-p", "plusdrive-format", "--bin",
         "plusdrive", "--", "build", str(folder), "-o", str(img), "--syx", f"firmware/{fw}", "--device", dev]
    )  # fmt: skip
    return img


def forge(
    good: bytes, device: int | None = None, runtime_major: int | None = None
) -> bytes:
    """A copy of a good `.dkm` with a header field changed and the file sha256 made right again: the DSP section for another
    device or another runtime major in the version the module needs. The menu reads only these header fields."""
    import hashlib
    import struct

    b = bytearray(good)
    if device is not None:
        # a DSP section of its own (64 zero bytes, appended) with the device word at offset 8: the menu reads only that word
        b += b"\0" * (-len(b) % 16)
        struct.pack_into(">II", b, 0x98, len(b), 64)
        b += b"\0" * 64
        struct.pack_into(">I", b, struct.unpack_from(">I", b, 0x98)[0] + 8, device)
    if runtime_major is not None:
        b[0x31] = runtime_major
    struct.pack_into(">I", b, 0x08, len(b))
    b[0x10:0x30] = bytes(32)
    b[0x10:0x30] = hashlib.sha256(bytes(b)).digest()
    return bytes(b)


class Plan:
    def __init__(self, path: pathlib.Path | dict) -> None:
        self.syms = (path if isinstance(path, dict) else json.loads(path.read_text()))[
            "symbols"
        ]

    def addr(self, name: str) -> int:
        """A module symbol by its name (`module@version:NAME`)."""
        for k, v in self.syms.items():
            if k.endswith(":" + name):
                return v
        raise KeyError(name)


def cstr(b: bytes) -> str:
    return b.split(b"\0")[0].decode("latin1")


def stack_env(image: str, plan: Plan | None = None) -> dict[str, str]:
    """DIGI_STACK_WATCH on the UI task's stack (tools.coldfire.task_stacks)."""
    from tools.coldfire import task_stacks

    _, ts, pop = task_stacks.tasks(image)
    ui = task_stacks.ui_task(ts, pop)
    return {"DIGI_STACK_WATCH": "0x%x-0x%x" % (ui.base, ui.top)}


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("cmd", choices=["run"])
    ap.add_argument("--image", default="dt2-1.16")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument(
        "--regress",
        action="store_true",
        help="also the stock menu scripts, stock against patched image",
    )
    ap.add_argument(
        "--stack-stock",
        action="store_true",
        help="the UI stack high-water of the stock SETTINGS and project scripts (save, load, new, manage, format) on the patched image",
    )
    a = ap.parse_args(argv)
    image = a.image
    syx, plan_path = patch(image, ["core/ui"], f"dkui-{image}")
    card = make_card(image)
    ok = True
    if a.stack_stock:
        env = stack_env(image)
        names = [
            n for n in REGRESS_SCRIPTS if n != "check_filesystem" or _has_path_fs(image)
        ]
        with ThreadPoolExecutor(max_workers=a.jobs) as pool:
            runs = list(
                pool.map(
                    lambda n: arena_safety.run(
                        image,
                        n,
                        OUT / image / ("stack-" + n),
                        card=card,
                        syx=syx,
                        allow_pc=arena_safety.plan_allow_pc(plan_path),
                        env_extra=env,
                    ),  # fmt: skip
                    names,
                )
            )
        for n, f in zip(names, runs, strict=True):
            m = f["stacks"][0]
            print(
                f"stack {n:16s} deepest {m['depth']} of {m['size']} bytes (pc {m['pc']})"
            )
    if a.regress:
        # the stock SETTINGS scripts of finding 25 (project, system and format menus, saves): the same card, stock image
        # against patched image; every dumped frame and the card sectors the firmware wrote must be equal
        names = [
            n for n in REGRESS_SCRIPTS if n != "check_filesystem" or _has_path_fs(image)
        ]
        stock = arena_safety.suite(
            image, names, OUT / image / "regress-stock", card, a.jobs, False
        )
        patched = arena_safety.suite(
            image, names, OUT / image / "regress-patched", card, a.jobs, False,
            run_kw={"syx": syx, "allow_pc": arena_safety.plan_allow_pc(plan_path)},
        )  # fmt: skip
        for st, pa in zip(stock, patched, strict=True):
            same_frames = st["frame_sha256"] == pa["frame_sha256"]
            same_card = st["card_ranges"] == pa["card_ranges"]
            good = (
                same_frames
                and same_card
                and pa["write_events"] == 0
                and not pa["flush_hits"]
                and not pa["errors"]
            )
            print(
                "regress %-16s %s  frames %d equal=%s  card ranges equal=%s  writes %s flush %s"
                % (st["script"], "PASS" if good else "FAIL", len(pa["frame_sha256"]), same_frames, same_card,
                   pa["write_events"], pa["flush_hits"])
            )  # fmt: skip
            ok &= good
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
