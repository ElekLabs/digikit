"""The tables the jrs/wave sound checks play: tests/rig/ref/saw-square-sine.i16 (three frames with mips, built by the module's own table
builder: tests/wt-host.c --rig) and tests/rig/ref/sine-raw.i16 (one raw frame).

    uv run python -m tools.devtools.rig_refs modules/machine/jrs/wave [--check]

The toml (tests/rig/wave.toml) is written by hand; this writes only the tables it names. Needs the host C compiler (`cc`)."""

from __future__ import annotations

import math
import struct
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[4]
SOURCES = ["tests/wt-host.c", "src/wt.c", "src/wt_gen.c", "src/wt_conv.c"]


def _write(path: Path, raw: bytes, check: bool) -> None:
    if check:
        same = path.is_file() and path.read_bytes() == raw
        print(f"{path.relative_to(ROOT)}: {'same' if same else 'DIFFERENT'}")
        if not same:
            raise SystemExit(1)
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(raw)
    print(f"{path.relative_to(ROOT)}: {len(raw) // 2} samples")


def generate(check: bool = False) -> None:
    module = HERE.parent
    with tempfile.TemporaryDirectory() as tmp:
        binary, table = Path(tmp) / "wt-host", Path(tmp) / "table.i16"
        subprocess.run(
            [
                "cc",
                "-std=c11",
                "-O1",
                "-I",
                str(module / "src"),
                *(str(module / s) for s in SOURCES),
                "-lm",
                "-o",
                str(binary),
            ],
            check=True,
        )
        subprocess.run([str(binary), "--rig", str(table)], check=True)
        _write(HERE / "rig/ref/saw-square-sine.i16", table.read_bytes(), check)
    sine = b"".join(
        struct.pack("<h", round(12000 * math.sin(2 * math.pi * i / 2048)))
        for i in range(2048)
    )
    _write(HERE / "rig/ref/sine-raw.i16", sine, check)
