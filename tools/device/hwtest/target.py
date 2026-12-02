"""The device under test: a Digitakt II over USB MIDI and USB audio (`HwTarget`), or the emulator running the same image (`EmuTarget`).

Both give the suite the same calls: `send` (through the allowlist in `guard.py`, always), `read`, `uploader`, `screenshot`, `sleep_ms` and `now_ms`
(wall time on the device, emulated time on the emulator), and `capture_start` / `capture_stop` (USB audio from the device through PortAudio, the
emulator's PCM tap). A test cannot reach a port or the emulator any other way.
"""

from __future__ import annotations

import collections
import contextlib
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from tools.device import devrpc, dkscreen
from tools.device.dkupload import Uploader, parse_reply, split_messages
from tools.device.hwtest import audio
from tools.device.hwtest.guard import Policy

EMU_IPS = 100_000_000  # emulated instructions per second (as tools.device.dkrun)


class TargetTimeout(TimeoutError):
    pass


class _UploadLink:
    """The transport `Uploader` expects, over a target (so every request passes the allowlist)."""

    def __init__(self, target: Target):
        self.target = target

    def send(self, msg: bytes) -> None:
        self.target.send(msg)

    def recv(self, timeout_s: float = 5.0) -> bytes:
        return self.target.read(lambda m: parse_reply(m) is not None, timeout_s)


class Target:
    kind = "?"

    def __init__(self, policy: Policy):
        self.policy = policy
        self.sent: collections.Counter[str] = collections.Counter()
        self.deadline: float | None = (
            None  # wall clock (time.monotonic) at which the current test is cut off
        )
        self.overflows = 0
        self._up: Uploader | None = None

    # -- the one way out
    def send(self, msg: bytes) -> None:
        name = self.policy.check(msg)
        self.check_deadline()
        self._send(msg)
        self.sent[name] += 1

    def uploader(self) -> Uploader:
        if self._up is None:
            self._up = Uploader(_UploadLink(self), skip_foreign=True)
        return self._up

    def screenshot(self) -> bytes:
        """The 1024 bytes of the OLED shadow buffer (the firmware's MidiRpc Screenshot)."""
        self.send(dkscreen.request_frame(1))
        msg = self.read(
            lambda m: (
                (r := devrpc.parse_reply(m)) is not None and r[0] == dkscreen.SCREENSHOT
            ),
            5.0,
        )
        return dkscreen.decode(msg)

    def check_deadline(self) -> None:
        if self.deadline is not None and time.monotonic() > self.deadline:
            self.deadline = None  # the teardown after the time-out may still talk
            raise TargetTimeout("the test ran past its time limit")

    # -- per target
    def _send(self, msg: bytes) -> None:
        raise NotImplementedError

    def read(self, accept: Callable[[bytes], bool], timeout_s: float) -> bytes:
        raise NotImplementedError

    def sleep_ms(self, ms: float) -> None:
        raise NotImplementedError

    def now_ms(self) -> float:
        raise NotImplementedError

    def capture_start(self, path: Path) -> None:
        """Start recording the device's output into PATH (a float WAV, written by `capture_stop`)."""
        raise NotImplementedError

    def capture_stop(self) -> Any:
        """Stop the capture, write its file and return it (frames x 2)."""
        raise NotImplementedError

    def sound_words(self) -> list[int] | None:
        """Every Sound word of the active pattern's 16 tracks, where the target can read memory (the emulator); else None."""
        return None

    def close(self) -> None:
        pass


class HwTarget(Target):
    """A real Digitakt II: python-rtmidi for MIDI, sounddevice (PortAudio) for its USB audio input, as tools/device/devprobe.py."""

    kind = "hw"

    def __init__(self, policy: Policy, port: str, audio_name: str | None):
        super().__init__(policy)
        import rtmidi

        self.mi, self.mo = rtmidi.MidiIn(), rtmidi.MidiOut()
        pi = next(
            (i for i, n in enumerate(self.mi.get_ports()) if port.lower() in n.lower()),
            None,
        )
        po = next(
            (i for i, n in enumerate(self.mo.get_ports()) if port.lower() in n.lower()),
            None,
        )
        if pi is None or po is None:
            raise SystemExit(f"no MIDI port matching {port!r}: {self.mi.get_ports()}")
        self.mi.open_port(pi)
        self.mo.open_port(po)
        self.mi.ignore_types(sysex=False, timing=True, active_sense=True)
        self.audio_name = audio_name or port
        self.inbox: collections.deque[bytes] = collections.deque(maxlen=256)
        self._stream: Any = None
        self._chunks: list[Any] = []
        self._path = Path("capture.wav")
        self._t0 = time.monotonic()

    def _send(self, msg: bytes) -> None:
        self.mo.send_message(list(msg))

    def _pump(self) -> None:
        while m := self.mi.get_message():
            data = bytes(m[0])
            if (
                data and data[0] == 0xF0
            ):  # only SysEx replies matter; the device's own notes and clock are dropped
                self.inbox.append(data)

    def read(self, accept: Callable[[bytes], bool], timeout_s: float) -> bytes:
        end = time.monotonic() + timeout_s
        while True:
            self._pump()
            for m in list(self.inbox):
                if accept(m):
                    self.inbox.remove(m)
                    return m
            if time.monotonic() > end:
                raise TargetTimeout("no reply from the device")
            self.check_deadline()
            time.sleep(0.001)

    def sleep_ms(self, ms: float) -> None:
        end = time.monotonic() + ms / 1000
        while (left := end - time.monotonic()) > 0:
            self.check_deadline()
            time.sleep(min(left, 0.05))

    def now_ms(self) -> float:
        return (time.monotonic() - self._t0) * 1000

    def capture_start(self, path: Path) -> None:
        import sounddevice  # lazy: only the device needs it

        dev = next(
            (
                i
                for i, d in enumerate(sounddevice.query_devices())
                if d["max_input_channels"] >= 2
                and self.audio_name.lower() in str(d["name"]).lower()
            ),
            None,
        )
        if dev is None:
            raise SystemExit(
                f"no audio input matching {self.audio_name!r} (USB audio of the Digitakt)"
            )
        self._chunks = []
        self._path = path

        def cb(indata: Any, frames: int, tinfo: Any, status: Any) -> None:
            self._chunks.append(indata[:, :2].copy())
            if status.input_overflow:
                self.overflows += 1

        self._stream = sounddevice.InputStream(
            device=dev, channels=2, samplerate=audio.RATE, dtype="float32", callback=cb
        )
        self._stream.start()

    def capture_stop(self) -> Any:
        import numpy as np

        if self._stream is not None:
            self._stream.stop()
            self._stream.close()
            self._stream = None
        x = (
            np.concatenate(self._chunks)
            if self._chunks
            else np.zeros((0, 2), dtype="float32")
        )
        audio.save(self._path, x)
        return x

    def close(self) -> None:
        if self._stream is not None:
            self._stream.close()
        for p in (self.mi, self.mo):
            with contextlib.suppress(Exception):  # the device may be gone already
                p.close_port()


class EmuTarget(Target):
    """The emulator (a private daemon that `emu.py` started): `midi.usb.in` / `midi.usb.out` for MIDI, `pcm.tap` for audio, stepped time."""

    kind = "emu"

    def __init__(self, policy: Policy, emu: Any):
        super().__init__(policy)
        self.emu = emu
        self.buf = bytearray()
        self.ready: list[bytes] = []
        self.stepped = 0
        self._capture: str | None = None

    def _send(self, msg: bytes) -> None:
        self.emu.usb_in(msg)

    def _step(self, n: int) -> None:
        self.emu.step(n)
        self.stepped += n

    def read(self, accept: Callable[[bytes], bool], timeout_s: float) -> bytes:
        spent = 0
        while True:
            self.buf += self.emu.usb_out()
            self.ready += split_messages(self.buf)
            for m in self.ready:
                if accept(m):
                    self.ready.remove(m)
                    return m
            del self.ready[:-64]
            if spent > timeout_s * EMU_IPS:
                raise TargetTimeout("no reply from the emulator")
            self.check_deadline()
            self._step(400_000)
            spent += 400_000

    def sleep_ms(self, ms: float) -> None:
        left = int(ms * EMU_IPS / 1000)
        while left > 0:
            self.check_deadline()
            n = min(left, 50_000_000)
            self._step(n)
            left -= n

    def now_ms(self) -> float:
        return self.stepped * 1000 / EMU_IPS

    def sound_words(self) -> list[int] | None:
        # the 16 Sound objects lie inline in the kit object: track t at *0x80004704 + 0x34 + 0x450 t, 72 parameter halfwords from +0x14
        kit = self.emu.peek32(0x80004704) or 0
        return [
            self.emu.peek32(kit + 0x34 + 0x450 * t + 0x14 + 4 * i) or 0
            for t in range(16)
            for i in range(36)
        ]

    def capture_start(self, path: Path) -> None:
        self._capture = str(path.resolve())
        self.emu.call("pcm.tap", action="start")
        self.emu.call("pcm.tap", action="capture", path=self._capture)

    def capture_stop(self) -> Any:
        self.emu.call("pcm.tap", action="capture_stop")
        if self._capture is None:
            raise RuntimeError("no capture running")
        path, self._capture = Path(self._capture), None
        return audio.load(path)
