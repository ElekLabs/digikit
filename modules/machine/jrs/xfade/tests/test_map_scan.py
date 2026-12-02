"""src/map_scan.c gives the onset map of tests/xfade_map.py word for word (the model the stretch's rig cases are made with)."""

import shutil
import subprocess
import sys

import numpy as np
import pytest
from support.paths import REPO_ROOT

HERE = REPO_ROOT / "modules/machine/jrs/xfade"
MAIN = r"""
#include <stdio.h>
#include <stdlib.h>
#include "map_scan.h"
/* argv: file of big-endian PCM16, channels, cap, frames a feed. Prints covered, count and the words. */
int main(int argc, char **argv) {
    static xfade_scan s;
    static unsigned char buf[1 << 22];
    FILE *f = fopen(argv[1], "rb");
    unsigned ch = (unsigned)atoi(argv[2]), chunk = (unsigned)atoi(argv[4]);
    size_t n = fread(buf, 1, sizeof(buf), f) / (2 * ch);
    (void)argc;
    xfade_scan_init(&s, (unsigned)atoi(argv[3]));
    for (size_t a = 0; a < n; a += chunk)
        if (!xfade_scan_feed(&s, buf + 2 * ch * a, n - a < chunk ? (unsigned)(n - a) : chunk, ch))
            break;
    xfade_scan_finish(&s);
    printf("%u %u", s.covered, s.count);
    for (unsigned i = 0; i < s.count; i++)
        printf(" %u", s.out[i]);
    printf("\n");
    return 0;
}
"""


def signals():
    sys.path.insert(0, str(HERE / "tests"))
    import stretch_metrics as sm  # type: ignore[import-not-found]

    rng = np.random.RandomState(3)
    # bursts of noise and tone at random frames, on two planes that differ
    y = np.zeros(60000)
    for at in np.sort(rng.randint(0, 58000, 40)):
        n = rng.randint(200, 2000)
        t = np.arange(n)
        y[at : at + n] += (
            rng.uniform(0.1, 1)
            * np.exp(-t / rng.uniform(50, 600))
            * (rng.uniform(-1, 1, n) + np.sin(t * rng.uniform(0.01, 0.3)))
        )
    burst = np.rint(8000 * y).clip(-32768, 32767).astype(np.int16)
    return [
        ("break", sm.break_plane(), None, 256),
        ("pairs", sm.pairs_plane(), None, 256),
        ("pluck", sm.pluck_plane(), None, 256),
        ("chord", sm.chord_plane(), None, 256),
        ("stereo", sm.break_plane(), burst[:15000], 256),
        ("bursts", burst, None, 256),
        ("full", burst, None, 5),  # more onsets than the list holds
        ("short", burst[:100], None, 256),
        ("odd", burst[:4999], burst[4999:9998], 256),
    ]


@pytest.mark.skipif(shutil.which("cc") is None, reason="no host C compiler")
def test_the_c_scan_is_the_model(tmp_path):
    sys.path.insert(0, str(HERE / "tests"))
    import xfade_map  # type: ignore[import-not-found]

    (tmp_path / "main.c").write_text(MAIN)
    binary = tmp_path / "scan"
    subprocess.run(
        ["cc", "-std=c99", "-O1", "-Wall", "-Wextra", "-Werror", "-I", str(HERE / "src"),
         str(tmp_path / "main.c"), str(HERE / "src/map_scan.c"), "-o", str(binary)],
        check=True,
    )  # fmt: skip
    found = 0
    for name, left, right, cap in signals():
        planes = [left] if right is None else [left, right]
        pcm = np.stack(planes, axis=1).astype(">i2").tobytes()
        path = tmp_path / f"{name}.pcm"
        path.write_bytes(pcm)
        words, covered = xfade_map.words(left, right, cap=cap)
        for chunk in (1024, 37):
            out = subprocess.run(
                [str(binary), str(path), str(len(planes)), str(cap), str(chunk)],
                check=True, capture_output=True, text=True,
            ).stdout.split()  # fmt: skip
            assert [int(v) for v in out] == [covered, len(words), *words], (name, chunk)
        found += len(words)
    assert found > 30  # (the signals have onsets)
