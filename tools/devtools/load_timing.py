"""Compare two runs of the sample-load timing measurement: one with no load and one with loads while a stock pattern plays.

The runs are made by modules/machine/digikit/shot/tests/shot-load-timing.manual.device.test.ts, which says how. For the capture
window of each run this compares every DSPI frame that the ColdFire sent to the DSP (note starts included) and every sample of the
stereo output, and reports the DSP's own block times (word 0 of the reply record; instructions on the emulator).

    uv run python -m tools.devtools.load_timing out/shot-timing/0 out/shot-timing/1
"""

from __future__ import annotations

import argparse
import json
import struct
from pathlib import Path

from tools.emulator.dspi_log import Frame, read_log

# The words of the DN2 1.12 frame that hold the note masks (a trig on 15 tracks reads 7fff there).
NOTE_MASK = slice(34, 38)
# From this byte on the frame is the tail that core/dsp-link uses (docs/findings/31, DN2); what lies before it is the stock firmware's.
STOCK_TX = slice(0, 0xA80)


def window(run: Path) -> list[Frame]:
    meta = json.loads((run / "run.json").read_text())
    return [f for f in read_log(meta["dspi"]) if meta["start"] <= f.index < meta["end"]]


def notes(frames: list[Frame]) -> list[tuple[int, str]]:
    return [
        (i, f.tx[NOTE_MASK].hex()) for i, f in enumerate(frames) if any(f.tx[NOTE_MASK])
    ]


def differing(a: list[bytes], b: list[bytes]) -> list[int]:
    return [i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y]


def block_times(frames: list[Frame]) -> list[int]:
    return [struct.unpack_from(">I", f.reply)[0] for f in frames if len(f.reply) >= 4]


def main() -> None:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("without", type=Path, help="the run with no load")
    parser.add_argument("loading", type=Path, help="the run with loads")
    args = parser.parse_args()
    a, b = window(args.without), window(args.loading)
    na, nb = notes(a), notes(b)
    print(f"frames: {len(a)} without, {len(b)} loading")
    print(
        f"note-on frames: {len(na)} without, {len(nb)} loading, same places and masks: {na == nb}"
    )
    moved = [(x, y) for x, y in zip(na, nb, strict=False) if x != y]
    if moved:
        print(f"first moved notes (frame, mask): {moved[:8]}")
    stock = differing([f.tx[STOCK_TX] for f in a], [f.tx[STOCK_TX] for f in b])
    print(
        f"frames sent to the DSP whose stock bytes differ: {len(stock)}, first {stock[:8]}"
    )
    ours = differing(
        [f.tx[STOCK_TX.stop :] for f in a], [f.tx[STOCK_TX.stop :] for f in b]
    )
    print(
        f"frames whose dsp-link tail differs (the track table of a loaded sample): {len(ours)}"
    )
    pa, pb = (
        (args.without / "play.wav").read_bytes()[44:],
        (args.loading / "play.wav").read_bytes()[44:],
    )
    size = min(len(pa), len(pb))
    first = next(
        (k // 8 for k in range(0, size, 8) if pa[k : k + 8] != pb[k : k + 8]), None
    )
    count = sum(pa[k : k + 8] != pb[k : k + 8] for k in range(0, size, 8))
    print(
        f"output frames: {len(pa) // 8} without, {len(pb) // 8} loading; differing {count}, first {first}"
    )
    for name, frames in (("without", a), ("loading", b)):
        times = block_times(frames)
        print(
            f"block time {name}: largest {max(times)}, mean {sum(times) // len(times)}"
        )


if __name__ == "__main__":
    main()
