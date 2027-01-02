"""The markers of a moved loop in the model of SHOT (shot_model.Markers) against the table of <dk/peer/loop_markers_in_force.h>."""

import pytest
import shot_model as model
from support.paths import REPO_ROOT

CASES = REPO_ROOT / "sdk" / "tests" / "sample" / "loop_markers_in_force_cases.txt"


def cases():
    for line in CASES.read_text().splitlines():
        if line and not line.startswith("#"):
            name, now = line.split("|")[0].split(None, 1)
            rest = [part.split() for part in line.split("|")[1:]]
            yield pytest.param([int(v) for v in now.split()], *rest, id=name)


@pytest.mark.parametrize("now,asked,block,want", cases())
def test_the_model_gives_the_markers_in_force_of_the_table(now, asked, block, want):
    sounding, frames, reverse, index = map(int, block[:4])
    markers = model.Markers()
    markers.first, markers.end, markers.at = now
    got = markers.take(
        tuple(map(int, asked)),
        index,
        int(float(block[4]) * 65536),
        reverse,
        sounding,
        frames,
    )
    assert [*got, int(markers.jump)] == [int(v) for v in want]
