"""The allowlist of the hardware suite (tools/device/hwtest/guard.py) refuses what could change the device beyond the scratch project:
OS images and other SysEx, store writes and deletes, other MidiRpc requests, a SELECT of another selection; and the suite runs no program."""

from __future__ import annotations

import ast
from pathlib import Path

import pytest

from tools.device import devrpc, dkproto
from tools.device.dkupload import frame, select_body
from tools.device.hwtest.guard import GuardError, Policy
from tools.firmware.build import encode_8in7

HWTEST = Path(__file__).resolve().parents[2] / "tools" / "device" / "hwtest"


def refused(msg: bytes, policy: Policy | None = None) -> bool:
    try:
        (policy or Policy()).check(msg)
    except GuardError:
        return True
    return False


@pytest.mark.parametrize(
    "cmd",
    [
        dkproto.CMD_BEGIN,
        dkproto.CMD_DATA,
        dkproto.CMD_END,
        dkproto.CMD_DELETE,
        dkproto.CMD_CLEAR,
        dkproto.CMD_RENAME,
        dkproto.CMD_MKDIR,
        dkproto.CMD_ABORT,
        dkproto.CMD_RELOAD,
        dkproto.CMD_LOAD,
        dkproto.CMD_UNLOAD,
        dkproto.CMD_RESTART,
        dkproto.CMD_SELECT,
        dkproto.SERVICE_CMD["SETUP"],
        dkproto.SERVICE_CMD["PEEK"],
        dkproto.SERVICE_CMD["USB_FAST_NONCE"],
    ],
)
def test_store_writes_deletes_and_restarts_are_refused(cmd: int) -> None:
    assert refused(frame(cmd, 1, b"\x01modules/x.dkm\x00"))


def test_reads_and_panel_input_pass() -> None:
    p = Policy()
    for cmd in (
        dkproto.CMD_INFO,
        dkproto.CMD_LIST,
        dkproto.CMD_MODULES,
        dkproto.CMD_SETTINGS,
        dkproto.SERVICE_CMD["LOG"],
    ):
        p.check(frame(cmd, 1, b"\x00"))
    p.check(frame(dkproto.SERVICE_CMD["REMOTE_KEY"], 2, bytes((10, 1))))
    p.check(frame(dkproto.SERVICE_CMD["REMOTE_TURN"], 3, bytes((1, 4))))
    p.check(bytes((0x90, 60, 100)))
    p.check(bytes((0x81, 60, 0)))
    p.check(bytes((0xB0, 123, 0)))
    p.check(devrpc.build_request(0x04, seq=1))


def test_os_images_and_other_sysex_are_refused() -> None:
    # the framing of an OS image and of an Elektron device message other than the MidiRpc Screenshot
    assert refused(
        bytes((0xF0, 0x00, 0x20, 0x3C, 0x10, 0x00))
        + encode_8in7(b"\x00\x01\x00\x00\x53firmware")
        + b"\xf7"
    )
    assert refused(bytes((0xF0, 0x00, 0x20, 0x3C, 0x0C, 0x00, 0x01, 0x02, 0xF7)))
    assert refused(bytes((0xF0, 0x7E, 0x7F, 0x06, 0x01, 0xF7)))
    assert refused(bytes((0xF0, 0x00, 0x20, 0x3C)))  # no F7


@pytest.mark.parametrize("rpc_type", [0x01, 0x10, 0x53, 0x20, 0x40])
def test_midirpc_other_than_screenshot_is_refused(rpc_type: int) -> None:
    assert refused(devrpc.build_request(rpc_type, seq=1, payload=b"x"))
    assert refused(
        devrpc.build_request(0x04, seq=1, payload=b"x")
    )  # a Screenshot with a payload is not one


@pytest.mark.parametrize(
    "msg",
    [
        bytes((0xC0, 5)),
        bytes((0xB0, 7, 100)),
        bytes((0xFA,)),
        bytes((0xE0, 0, 64)),
        bytes((0xB0, 123, 1)),
    ],
)
def test_other_midi_is_refused(msg: bytes) -> None:
    assert refused(msg)


def test_select_restores_only_the_starting_selection() -> None:
    p = Policy()
    start = ["modules/digikit-remote.dkm", "modules/jrs-xfade.dkm"]
    p.remember_selection(start)
    sel = frame(dkproto.CMD_SELECT, 1, select_body(start))
    assert refused(sel, p)  # not armed
    p.arm_restore()
    assert refused(
        frame(dkproto.CMD_SELECT, 1, select_body(["modules/jrs-xfade.dkm"])), p
    )
    p.arm_restore()
    p.check(sel)
    p.check(frame(dkproto.CMD_RESTART, 2))
    assert refused(frame(dkproto.CMD_RESTART, 3), p)  # once
    assert refused(sel, p)  # disarmed


def test_the_suite_runs_no_program_and_no_flash_or_package_install() -> None:
    # no process launch and no patchkit (flash, syspkg, pack): only emu.py may start the emulator daemon through the harness's launcher
    for f in HWTEST.rglob("*.py"):
        tree = ast.parse(f.read_text())
        for node in ast.walk(tree):
            names = []
            if isinstance(node, ast.Import):
                names = [a.name for a in node.names]
            elif isinstance(node, ast.ImportFrom):
                names = [f"{node.module}.{a.name}" for a in node.names]
            for n in names:
                assert not n.startswith(
                    (
                        "subprocess",
                        "multiprocessing",
                        "os.system",
                        "tools.device.dkrun",
                        "tools.device.dkupload.main",
                    )
                ), f"{f.name}: {n}"
                if n.startswith("tools.patchkit"):
                    assert f.name == "emu.py" and n == "tools.patchkit.pk_harness", (
                        f"{f.name}: {n}"
                    )
            if isinstance(node, ast.Attribute):
                assert node.attr not in {
                    "system",
                    "popen",
                    "Popen",
                    "flash",
                    "syspkg",
                    "put",
                    "put_file",
                    "rm",
                    "rename",
                    "select",
                    "restart",
                    "reload",
                    "unload",
                    "begin",
                }, f"{f.name}:{node.lineno}: .{node.attr}"


def test_every_send_goes_through_the_policy() -> None:
    # only target.py touches a port or the emulator's MIDI input, and only in `_send` (called by `send`, after `check`)
    for f in HWTEST.rglob("*.py"):
        text = f.read_text()
        for pat in ("send_message(", "usb_in(", "midi_in("):
            if pat in text:
                assert f.name == "target.py", f"{f.name} sends with {pat}"
    t = (HWTEST / "target.py").read_text()
    assert t.count("send_message(") == 1 and t.count("usb_in(") == 1
    assert "name = self.policy.check(msg)" in t
