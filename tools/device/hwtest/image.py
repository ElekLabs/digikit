"""What the device must report for out/patch/devtest-flash.syx: the runtime version of its patch record and the image id stamped in its MAIN OS
(the 8 bytes after the marker `DKIMGID1`, packages/patchkit/src/imageid.rs). Read from the local file only; nothing is sent."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[3]
FLASH = ROOT / "out" / "patch" / "devtest-flash.syx"
MARKER = b"DKIMGID1"
MAIN_SECTION = 3


def expected(syx: Path = FLASH) -> dict[str, Any]:
    from tools.firmware.container import sections
    from tools.firmware.elz import depack_section
    from tools.firmware.extract import classify

    c, secs = sections(str(syx))
    image_id = None
    for sid, off, clen, _ in secs:
        if sid == MAIN_SECTION:
            kind, payload = classify(bytes(c[off : off + clen]))
            main = depack_section(payload) if kind == "packed" else payload
            at = main.find(MARKER)
            if at < 0 or main.find(MARKER, at + 1) >= 0:
                raise ValueError(f"{syx.name}: no single image id marker")
            image_id = main[at + 8 : at + 16].hex()
    plan = json.loads(syx.with_name(syx.stem + ".plan.json").read_text())
    rt = next(m for m in plan["modules"] if m.startswith("core/runtime@"))
    major, minor, patch = (int(v) for v in re.findall(r"\d+", rt.split("@")[1])[:3])
    return {"image_id": image_id, "runtime": major << 16 | minor << 8 | patch}
