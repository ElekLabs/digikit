"""The allowlist of everything the hardware suite may send to a Digitakt II. Every byte the suite sends passes `Policy.check`.

The suite talks to the device through one link (`target.py`), and that link calls `check` before each message. What passes:

- digikit store requests that only read: INFO, LIST, MODULES, CAPACITY, SETTINGS (the read-only settings record), LOG and LOGCFG (the debug
  module's log and its levels, RAM only);
- digikit/remote requests: REMOTE_STATE, REMOTE_KEY, REMOTE_TURN, REMOTE_RELEASE (panel input, as a user's fingers);
- SELECT with exactly the selection read at the start of the run, and RESTART right after it (`arm_restore`): the only way back to it;
- the firmware's MidiRpc Screenshot request (device 0x10, type 0x04, no payload), nothing else of that protocol;
- MIDI note on and note off, and the controllers 120 (all sound off) and 123 (all notes off) with value 0.

Everything else is refused before it reaches the port: store writes (BEGIN, DATA, END), DELETE, CLEAR, RENAME, MKDIR, ABORT, RELOAD, LOAD,
UNLOAD, SETUP, PEEK, every other MidiRpc type (file transfer, firmware update), any other SysEx (an OS image), program changes, clock and
transport messages. The suite never runs patchkit (flash, syspkg) or any other program: `tests/digikit/test_hwtest_guard.py` checks the
package's sources for it.
"""

from __future__ import annotations

from tools.device import devrpc, dkproto
from tools.device.dkupload import PREFIX
from tools.device.midisniff import unpack_8in7

SCREENSHOT = 0x04

#: digikit commands that read the device or give panel input
READ_CMDS = {
    dkproto.CMD_INFO: "INFO",
    dkproto.CMD_LIST: "LIST",
    dkproto.CMD_MODULES: "MODULES",
    dkproto.CMD_CAPACITY: "CAPACITY",
    dkproto.CMD_SETTINGS: "SETTINGS",
    dkproto.SERVICE_CMD["LOG"]: "LOG",
    dkproto.SERVICE_CMD["LOGCFG"]: "LOGCFG",
    dkproto.SERVICE_CMD["REMOTE_STATE"]: "REMOTE_STATE",
    dkproto.SERVICE_CMD["REMOTE_KEY"]: "REMOTE_KEY",
    dkproto.SERVICE_CMD["REMOTE_TURN"]: "REMOTE_TURN",
    dkproto.SERVICE_CMD["REMOTE_RELEASE"]: "REMOTE_RELEASE",
}
#: controllers allowed on any channel, value 0 only
CONTROLLERS = {120, 123}


class GuardError(RuntimeError):
    """A message the allowlist refuses; nothing was sent."""


def select_paths(body: bytes) -> list[str]:
    """The store paths of a SELECT body (`u8 n`, then each path and a NUL)."""
    if not body:
        raise GuardError("SELECT without a body")
    parts = body[1:].split(b"\0")
    paths = [p.decode(errors="replace") for p in parts[: body[0]]]
    if len(paths) != body[0]:
        raise GuardError("SELECT body is malformed")
    return paths


class Policy:
    """The allowlist, with the one stateful rule: SELECT and RESTART only to restore the selection read at the start."""

    def __init__(self) -> None:
        self._start_selection: list[str] | None = None
        self._restore_armed = False
        self._restart_allowed = False

    def remember_selection(self, paths: list[str]) -> None:
        """The selection the device had at the start (store paths, load order). Set once."""
        if self._start_selection is None:
            self._start_selection = list(paths)

    def arm_restore(self) -> None:
        """Allow one SELECT of the remembered selection and the RESTART after it."""
        if self._start_selection is None:
            raise GuardError("no selection was read at the start: nothing to restore")
        self._restore_armed = True

    def check(self, msg: bytes) -> str:
        """Raise `GuardError` unless MSG is allowed; returns its name."""
        if not msg:
            raise GuardError("empty message")
        if msg[0] != 0xF0:
            return self._check_channel(msg)
        if msg[-1] != 0xF7:
            raise GuardError("SysEx without F7")
        if msg[:4] == PREFIX:
            return self._check_digikit(msg)
        if msg[: len(devrpc.HDR)] == devrpc.HDR:
            return self._check_rpc(msg)
        raise GuardError(
            f"SysEx {msg[:6].hex(' ')} is not on the allowlist (no OS image, no other device protocol)"
        )

    def _check_channel(self, msg: bytes) -> str:
        status = msg[0]
        if len(msg) != 3 or any(b > 0x7F for b in msg[1:]):
            raise GuardError(f"MIDI message {msg.hex(' ')} is not on the allowlist")
        kind = status & 0xF0
        if kind in (0x80, 0x90):
            return "NOTE"
        if kind == 0xB0 and msg[1] in CONTROLLERS and msg[2] == 0:
            return "ALL_OFF"
        raise GuardError(f"MIDI message {msg.hex(' ')} is not on the allowlist")

    def _check_digikit(self, msg: bytes) -> str:
        if len(msg) < 8:
            raise GuardError("digikit request too short")
        cmd = msg[5] & 0x7F
        if cmd in READ_CMDS:
            self._restart_allowed = (
                False  # RESTART must follow the restoring SELECT at once
            )
            return READ_CMDS[cmd]
        if cmd == dkproto.CMD_SELECT:
            paths = select_paths(unpack_8in7(msg[7:-1]))
            if not self._restore_armed or paths != self._start_selection:
                raise GuardError(
                    f"SELECT {paths} refused: only the selection read at the start ({self._start_selection}) may be restored"
                )
            self._restore_armed = False
            self._restart_allowed = True
            return "SELECT"
        if cmd == dkproto.CMD_RESTART:
            if not self._restart_allowed:
                raise GuardError(
                    "RESTART refused: only right after restoring the selection"
                )
            self._restart_allowed = False
            return "RESTART"
        name = next(
            (k for k, v in vars(dkproto).items() if k.startswith("CMD_") and v == cmd),
            None,
        ) or next((k for k, v in dkproto.SERVICE_CMD.items() if v == cmd), f"{cmd:#x}")
        raise GuardError(f"digikit command {name} is not on the allowlist")

    def _check_rpc(self, msg: bytes) -> str:
        body = unpack_8in7(msg[len(devrpc.HDR) : -1])
        if len(body) != 5 or body[2:4] != b"\0\0" or body[4] != SCREENSHOT:
            kind = body[4] if len(body) > 4 else None
            raise GuardError(
                f"MidiRpc request type {kind} is not on the allowlist (only Screenshot)"
            )
        return "SCREENSHOT"
