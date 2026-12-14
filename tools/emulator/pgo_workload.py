"""What a PGO training runs: the inputs of each training target, as JSON for `wb pgo train` (tools/devtools/pgo/trainer.mjs).

    uv run python -m tools.emulator.pgo_workload plan --device dn2|dt2|both [--fixture-dn2 DIR] [--fixture-dt2 DIR]

The workload lists are tests/scenarios/pgo-train.json (also read by the profile key). This module resolves what the lists need on
this machine: the private ready inputs, the one-sample DT2 card, the replay fixtures, the fast-tier region lists of each firmware
and the scenario files as JSON. It prints one object and builds and runs nothing; a missing input exits with its fix.

    dn2   {kind: "app", env, expectedFrames, ...}       the desktop app runs `--pgo-train` (the `coupled_ready_exactness` gate)
    dt2   {kind: "coupled", items: [...], ...}          one `coupled-run` process per item
    both  the same, with the region lists of each item named for its engine slot

Every plan has `inputs` (the files, regions and workload the profile record keeps that the key does not cover), `record` (fields of
the record that only this module knows) and `workloadText`.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
from tools.emulator import digi_env, runtime_fixture  # noqa: E402

WORKLOAD = "desktop-bin"
EXPECTED_FRAMES = 1139
# One pass of the deterministic workload gave host instruction counts within 0.03% of four on dn2-reset, dn2 and dt2.
TRAIN_RUNS = 1
_WORKLOADS = json.loads((ROOT / "tests" / "scenarios" / "pgo-train.json").read_text())
DN2_WORKLOAD = [(f, n) for f, n in _WORKLOADS["dn2"]]
DT2_WORKLOAD = [(f, n) for f, n in _WORKLOADS["dt2"]]
# One runtime replay per device: (scenario file, scenario, seconds or None for the scenario's own).
REPLAYS = {d: (f, n, s) for d, (f, n, s) in _WORKLOADS["replays"].items()}


def _tiers(environ: dict[str, str]):
    return digi_env.resolve_tiers("pgo", digi_env.firmware(environ), "", environ)


def _regions() -> tuple[str, str, str]:
    """(fast regions, fallback regions, block-translation roots) of the DN2 app run."""
    tiers = _tiers(dict(os.environ))
    return tuple(
        tiers.effective(name)
        for name in (
            "SHARC_FAST_REGIONS",
            "SHARC_FAST_FALLBACK_REGIONS",
            "SHARC_BLOCKTRANS",
        )
    )  # type: ignore[return-value]


def _ready_files(device: str) -> dict[str, str]:
    return {k: str(v) for k, v in digi_env.ready_inputs(device=device).items()}


def _require(found: dict[str, str]) -> None:
    missing = [f"{k}: {v}" for k, v in found.items() if not pathlib.Path(v).exists()]
    if missing:
        raise SystemExit("missing private inputs:\n  " + "\n  ".join(missing))


def _scenario_path(file: str) -> str:
    from tools.emulator import coupled

    return str(coupled.scenario_path(ROOT / file))


def _item(label, device, file, names, input_args, fast_syx, seconds=None, slots=False):
    fast = digi_env.fast_env(dict(os.environ), syx=fast_syx, context="pgo")
    return {
        "label": label,
        "device": device,
        "scenariosFile": file,
        "scenarios": _scenario_path(file),
        "names": list(names),
        "inputArgs": list(input_args),
        "seconds": seconds,
        "env": digi_env.slot_env(device, fast) if slots else fast,
        "fastSyx": str(fast_syx),
    }


def _ready_args(inputs: dict[str, str], card_args: list[str]) -> list[str]:
    return [
        "--syx", inputs["firmware"],
        "--dsp-image", inputs["DSP image"],
        "--dsp-state", inputs["DSP state"],
        "--cf-snapshot", inputs["CF snapshot"],
        *card_args,
    ]  # fmt: skip


def _fast_lists(items: list[dict]) -> dict[str, dict[str, str]]:
    return {
        item["label"]: {
            k: v
            for k, v in item["env"].items()
            if k.startswith(("SHARC_FAST_", "SHARC_BLOCKTRANS"))
        }
        for item in items
    }


def _dt2_items(slots: bool) -> tuple[list[dict], dict[str, str]]:
    from tools.emulator import dt2_sample_check

    found, card_args = dt2_sample_check.card_inputs()
    inputs = {k: str(v) for k, v in found.items()}
    card = card_args[card_args.index("--card-image") + 1]
    items = [
        _item(
            f"dt2-{pathlib.Path(file).stem}", "dt2", file, names,
            _ready_args(inputs, card_args), pathlib.Path(inputs["firmware"]), slots=slots,
        )
        for file, names in DT2_WORKLOAD
    ]  # fmt: skip
    return items, {**{f"dt2 {k}": v for k, v in inputs.items()}, "dt2 card": card}


def plan_dn2() -> dict:
    fast, fallback, blocktrans = _regions()
    ready = {f"dn2 {k}": v for k, v in _ready_files("dn2").items()}
    fixtures = pathlib.Path(
        os.environ.get("DIGI_COUPLED_FIXTURES", str(digi_env.READY))
    )
    _require({**ready, "fixtures": str(fixtures)})
    for path in sorted(p for p in fixtures.rglob("*") if p.is_file()):
        ready[f"fixtures {path.name}"] = str(path)
    return {
        "kind": "app",
        "env": {
            "NOTE_EVENTS": "trig",
            "DIGI_COUPLED_FIXTURES": str(fixtures),
            "DIGI_COUPLED_SYX": str(digi_env.firmware()),
            "DN2_PROFILE_LINK": "1",
            "SHARC_FAST_REGIONS": fast,
            "SHARC_FAST_FALLBACK_REGIONS": fallback,
            "SHARC_BLOCKTRANS": blocktrans,
        },
        "expectedFrames": EXPECTED_FRAMES,
        "items": [],
        "inputs": {
            "scenarios": [],
            "ready": ready,
            "regions": [fast, fallback, blocktrans],
            "workload": [WORKLOAD, EXPECTED_FRAMES],
        },
        "record": {
            "fallback_regions": fallback,
            "fast_regions": fast,
            "blocktrans": blocktrans,
        },
        "workloadText": f"{WORKLOAD} --pgo-train",
    }


def plan_dt2() -> dict:
    items, ready = _dt2_items(slots=False)
    fast_env = _fast_lists(items)[items[0]["label"]]
    return {
        "kind": "coupled",
        "items": items,
        "inputs": {
            "scenarios": sorted({f for f, _ in DT2_WORKLOAD}),
            "ready": ready,
            "regions": fast_env,
            "workload": DT2_WORKLOAD,
        },
        "record": {"fast_env": fast_env},
        "workloadText": DT2_WORKLOAD,
    }


def plan_both(fixture_dn2: str | None, fixture_dt2: str | None) -> dict:
    fixtures = {
        "dn2": runtime_fixture.load_fixture("dn2", fixture_dn2),
        "dt2": runtime_fixture.load_fixture("dt2", fixture_dt2),
    }
    reset = runtime_fixture.load_reset_fixture()
    ready = _ready_files("dn2")
    _require(ready)
    items = [
        _item(
            f"dn2-{pathlib.Path(file).stem}", "dn2", file, names,
            _ready_args(ready, []), pathlib.Path(ready["firmware"]), slots=True,
        )
        for file, names in DN2_WORKLOAD
    ]  # fmt: skip
    dt2_items, dt2_ready = _dt2_items(slots=True)
    items += dt2_items
    replays = [(d, f"{d}-replay", fixtures[d]) for d in digi_env.SLOT_DEVICES]
    if reset is not None:
        replays.append(("dn2", "dn2-reset-replay", reset))
    for device, label, fixture in replays:
        file, name, seconds = REPLAYS[device]
        firmware = fixture.files["firmware"]
        assert firmware is not None
        items.append(
            _item(
                f"{label}-{name}", device, file, [name], fixture.input_args(),
                # The tier tables are keyed by the stock firmware.
                digi_env.base_firmware(firmware), seconds, slots=True,
            )
        )  # fmt: skip
    records = {
        **{d: fx.record() for d, fx in fixtures.items()},
        **({"dn2-reset": reset.record()} if reset is not None else {}),
    }
    return {
        "kind": "coupled",
        "items": items,
        "inputs": {
            "scenarios": sorted(
                {f for f, _ in (*DN2_WORKLOAD, *DT2_WORKLOAD)}
                | {f for f, _, _ in REPLAYS.values()}
            ),
            "ready": {**{f"dn2 {k}": v for k, v in ready.items()}, **dt2_ready},
            "regions": _fast_lists(items),
            "workload": [DN2_WORKLOAD, DT2_WORKLOAD, REPLAYS],
        },
        "fixtures": records,
        "record": {"fast_env": _fast_lists(items), "fixtures": records},
        "workloadText": [
            f"{i['label']}:{i['scenariosFile']}={'+'.join(i['names'])}" for i in items
        ],
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("what", choices=["plan"])
    parser.add_argument("--device", choices=["dn2", "dt2", "both"], required=True)
    parser.add_argument(
        "--gen", help="the DN2 (dt2: the DT2) generated core: refused when it is stale"
    )
    parser.add_argument("--gen2", help="both: the DT2 generated core")
    parser.add_argument("--fixture-dn2")
    parser.add_argument("--fixture-dt2")
    args = parser.parse_args(argv)
    for gen in (args.gen, args.gen2):
        if gen:
            digi_env.check_generated(pathlib.Path(gen))
    plan = {
        "dn2": plan_dn2,
        "dt2": plan_dt2,
        "both": lambda: plan_both(args.fixture_dn2, args.fixture_dt2),
    }[args.device]()
    print(json.dumps(plan))
    return 0


if __name__ == "__main__":
    sys.exit(main())
