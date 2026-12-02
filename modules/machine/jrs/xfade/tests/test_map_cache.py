"""src/map_cache.c: a bucket of the onset-map cache finds what was put, drops the least recently used entries when it is full and
refuses a file that is not a whole bucket."""

import shutil
import subprocess

import pytest
from support.paths import REPO_ROOT

HERE = REPO_ROOT / "modules/machine/jrs/xfade"
MAIN = r"""
#include <assert.h>
#include <string.h>
#include "map_cache.h"
int main(void) {
    static uint32_t b[64], on[XFADE_CACHE_ONSETS], copy[64];
    const uint32_t *e;
    for (unsigned i = 0; i < XFADE_CACHE_ONSETS; i++) on[i] = 1000 + i;
    xfade_cache_reset(b);
    assert(xfade_cache_valid(b, 4, 64) && !xfade_cache_find(b, 1, 2));
    /* three lists of 6 onsets: 4 + 3 * 10 words */
    assert(xfade_cache_put(b, 64, 0xa1, 10, 500, 6, on) == 0);
    assert(xfade_cache_put(b, 64, 0xa2, 20, 600, 6, on + 1) == 0);
    assert(xfade_cache_put(b, 64, 0xa3, 30, 700, 6, on + 2) == 0);
    assert(b[2] == 34);
    e = xfade_cache_find(b, 0xa1, 10);            /* the oldest: found, and now the most recent */
    assert(e && e[0] == 500 && e[1] == 6 && e[2] == 1000 && e[7] == 1005 && b[4] == 0xa1);
    assert(!xfade_cache_find(b, 0xa1, 11));       /* the same hash, other bytes */
    /* a list of 40 onsets needs 44 words and 30 are free: two entries leave, the least recently used (a2, then a3) */
    assert(xfade_cache_put(b, 64, 0xa4, 40, 800, 40, on) == 2);
    assert(xfade_cache_find(b, 0xa1, 10) && xfade_cache_find(b, 0xa4, 40));
    assert(!xfade_cache_find(b, 0xa2, 20) && !xfade_cache_find(b, 0xa3, 30));
    /* the same sample again replaces its entry */
    assert(xfade_cache_put(b, 64, 0xa1, 10, 501, 2, on) == 0);
    e = xfade_cache_find(b, 0xa1, 10);
    assert(e && e[0] == 501 && e[1] == 2 && b[2] == 4 + 6 + 44);
    /* a list that cannot fit changes nothing */
    assert(xfade_cache_put(b, 64, 0xa5, 50, 1, 57, on) == -1 && b[2] == 54);
    assert(xfade_cache_put(b, 64, 0xa5, 50, 1, XFADE_CACHE_ONSETS + 1, on) == -1);
    /* a sealed bucket is valid; a changed word, a cut file, another version or a count that runs past the end is not */
    assert(xfade_cache_sum(b) != b[3]);
    xfade_cache_seal(b);
    assert(xfade_cache_valid(b, 64, 64) && xfade_cache_valid(b, 54, 64));
    assert(!xfade_cache_valid(b, 53, 64) && !xfade_cache_valid(b, 64, 40) && !xfade_cache_valid(b, 3, 64));
    memcpy(copy, b, sizeof(b));
    copy[20] ^= 1;
    assert(!xfade_cache_valid(copy, 64, 64));
    memcpy(copy, b, sizeof(b));
    copy[1] = 2;
    assert(!xfade_cache_valid(copy, 64, 64));
    memcpy(copy, b, sizeof(b));
    copy[7] = 200;                                /* the first entry's count */
    xfade_cache_seal(copy);
    assert(!xfade_cache_valid(copy, 64, 64));
    memset(copy, 0, sizeof(copy));
    assert(!xfade_cache_valid(copy, 64, 64));
    return 0;
}
"""


@pytest.mark.skipif(shutil.which("cc") is None, reason="no host C compiler")
def test_a_cache_bucket(tmp_path):
    (tmp_path / "main.c").write_text(MAIN)
    binary = tmp_path / "cache"
    subprocess.run(
        ["cc", "-std=c99", "-Wall", "-Wextra", "-Werror", "-fsanitize=address,undefined", "-I", str(HERE / "src"),
         str(tmp_path / "main.c"), str(HERE / "src/map_cache.c"), "-o", str(binary)],
        check=True,
    )  # fmt: skip
    subprocess.run([str(binary)], check=True)
