"""boot: the device runs the device-test image and its modules, healthy.

- INFO: runtime version and image id are those of out/patch/devtest-flash.syx (its patch record and the id stamped in its MAIN OS), not safe
  mode, no crash record, the store writable;
- MODULES: digikit/remote, digikit/debug and jrs/xfade loaded, no guard fault, no guard off;
- a HEALTH event within HEALTH_WAIT_S with the CPU and DSP load below the limits; digikit/remote enabled.
"""

from __future__ import annotations

from typing import Any

from tools.device import dkupload as D
from tools.device.hwtest import image

ID = "boot"
TIMEOUT_S = 60
NEEDED = ("digikit/remote", "digikit/debug", "jrs/xfade")
HEALTH_WAIT_S = 12  # HEALTH comes every 10 s
CPU_MAX_PCT = 80.0
DSP_MAX_PCT = 80.0


def run(ctx: Any) -> None:
    up = ctx.t.uploader()
    info = up.info()
    want = image.expected()
    ctx.metrics.update(
        runtime=D.fmt_runtime(info["runtime"]), image_id=info["image_id"], expected=want
    )
    ctx.check(
        info["runtime"] == want["runtime"],
        f"runtime {D.fmt_runtime(info['runtime'])}, the image has {D.fmt_runtime(want['runtime'])}",
    )
    ctx.check(
        info["image_id"] == want["image_id"],
        f"image id {info['image_id']}, devtest-flash.syx has {want['image_id']}",
    )
    ctx.check(
        not info["safe"] and not info["crash_found"], "safe mode or a crash record"
    )
    ctx.check(not info["card_read_only"], "the store is read-only")
    mods = {m["name"]: m for m in up.modules()["modules"]}
    ctx.metrics["modules"] = {
        n: {"faults": m["faults"], "guard_off": m["guard_off"]} for n, m in mods.items()
    }
    missing = [n for n in NEEDED if n not in mods]
    ctx.check(not missing, f"not loaded: {missing} (loaded: {sorted(mods)})")
    bad = [n for n, m in mods.items() if m["faults"] or m["guard_off"]]
    ctx.check(not bad, f"guard faults: {bad}")
    ctx.check(up.remote_state()["enabled"] == 1, "digikit/remote is not enabled")
    h = None
    for _ in range(HEALTH_WAIT_S * 2):
        ctx.log.poll()
        h = ctx.health.last
        if h:
            break
        ctx.t.sleep_ms(500)
    ctx.check(h is not None, f"no HEALTH event in {HEALTH_WAIT_S} s")
    assert h is not None
    ctx.metrics["health"] = h
    ctx.check((h.get("cpu_pct") or 0) < CPU_MAX_PCT, f"HEALTH cpu {h.get('cpu_pct')} %")
    ctx.check(
        (h.get("dsp_max_pct") or 0) < DSP_MAX_PCT,
        f"HEALTH dsp max {h.get('dsp_max_pct')} %",
    )
    ctx.check(not ctx.health.faults, f"fault events: {ctx.health.faults}")
