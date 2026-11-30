"""The emulator as a stand-in for the device: a private daemon (no window, no sound card) on the stock DT2 1.17 image patched with the
`devtest` set, which is byte for byte `out/patch/devtest-flash.syx`, and a card that holds what the device holds after `out/devtest/HOWTO.md`:
the system package, the port file, the services, digikit/debug, digikit/remote and XFADE, selected in that order, plus the suite's test sample.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
from pathlib import Path
from typing import Any

from tools.device.hwtest import audio

ROOT = Path(__file__).resolve().parents[3]
DEVTEST = ROOT / "out" / "devtest"
FLASH = ROOT / "out" / "patch" / "devtest-flash.syx"
SAMPLE_NAME = "0-hwtest.wav"  # sorts first among the card's files: the browser row after `..` and `Factory`
# card path under digikit/ -> file in out/devtest
STORE = {
    "digikit/system.dksp": "system.dksp",
    "ports/dt2-1.17.dkport": "dt2-1.17.dkport",
    "services/machines.dks": "machines.dks",
    "services/samples.dks": "samples.dks",
    "modules/digikit-remote.dkm": "digikit-remote.dkm",
    "modules/digikit-debug.dkm": "digikit-debug.dkm",
    "modules/jrs-xfade.dkm": "jrs-xfade.dkm",
}
SELECTION = [
    "modules/digikit-remote.dkm",
    "modules/digikit-debug.dkm",
    "modules/jrs-xfade.dkm",
]


def make_card(card: Path) -> None:
    from tools.emulator import card_check

    shutil.rmtree(card, ignore_errors=True)
    card_check.make_samples(card)
    audio.tone_wav(card / SAMPLE_NAME)
    for dst, src in STORE.items():
        path = card / "digikit" / dst
        path.parent.mkdir(parents=True, exist_ok=True)
        if not (DEVTEST / src).is_file():
            raise SystemExit(
                f"{DEVTEST / src} is missing: build the device-test files first (out/devtest/HOWTO.md)"
            )
        shutil.copy(DEVTEST / src, path)
    (card / "digikit" / "selection.txt").write_text(
        "".join(p + "\n" for p in SELECTION)
    )


KEEP = ROOT / "out" / "runs" / "hw" / "emu-keep"


def reuse() -> Any:
    """`--keep-emu`: the daemon a previous run left running (prepared), or None."""
    from tools.control.digi_client import Emu

    try:
        return Emu.connect(run_dir=KEEP / "emu-run")
    except (FileNotFoundError, OSError):
        return None


def detach(emu: Any) -> None:
    """Leave the daemon running for the next `--keep-emu` run (stop it with `kill` of the pid in out/runs/hw/emu-keep/emu-run/current.json)."""
    emu._proc = None
    emu._run_dir = None
    emu.close()


def start(run: Path) -> Any:
    """Spawn the daemon, boot the devtest image on the prepared card and return the connected `Emu` (paused). Raises when the image the
    emulator patched is not the flash image."""
    from tools.control.digi_client import Emu
    from tools.patchkit import pk_harness as H

    daemons = ROOT / "dist" / "daemons.json"
    if (
        daemons.is_file()
    ):  # the daemon and SHARC core the Nx prerequisite built (`digi-control:daemons`)
        for k, v in json.loads(daemons.read_text()).items():
            os.environ.setdefault(k, v)
    syx, ready = H.firmware_inputs(H.Cell("dt2", "1.17"))
    card = run / "emu-card"
    make_card(card)
    emu = Emu.spawn_coupled(
        syx,
        ready,
        timeout=300,
        binary=H.daemon_binary("dt2", syx),
        run_dir=run / "emu-run",
    )
    try:
        c = emu.call("card.load", dir=str(card))["card"]
        r = emu.call(
            "firmware.load",
            syx=str(syx),
            runtime=True,
            patch_set="devtest",
            force=True,
            auto_no=True,
            start="auto",
            card=c,
        )
        want = (
            hashlib.sha256(FLASH.read_bytes()).hexdigest() if FLASH.is_file() else None
        )
        if want and r.get("syx_sha256") != want:
            raise SystemExit(
                f"the emulator's devtest image {r.get('syx_sha256')} is not {FLASH.name} ({want})"
            )
        emu.subscribe()
    except BaseException:
        stop(emu)
        raise
    return emu


def stop(emu: Any) -> None:
    emu.__exit__(None, None, None)
