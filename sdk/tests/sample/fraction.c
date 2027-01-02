/* Host test of the one proportion of the sample code (sdk/src/sample/fraction.c) against the 64-bit product. */
#include <assert.h>
#include <stdint.h>
#include "../../src/sample/fraction.h"

static uint32_t seed = 0x12345678u;
static uint32_t next(void)
{
    seed = seed * 1664525u + 1013904223u;
    return seed;
}

int main(void)
{
    /* the cases that matter: the whole word range over 2^25 frames, the zoom's offset, a plot wider than 256 columns */
    for (int i = 0; i < 20000; i++) {
        uint32_t shift = next() % 24, d = next() >> shift, value, n;
        d = d ? d : 1;
        value = next() % 2 == 0 ? (uint32_t)(next() % ((uint64_t)d + 1)) : d;
        shift = next() % 32;
        n = next() >> shift;
        uint64_t want = (uint64_t)value * n / d;
        if (want <= 0xffffffffu)
            assert(dk_sample_fraction(value, n, d) == (uint32_t)want);
    }
    assert(dk_sample_fraction(1u << 25, 0x7f00, 0x7f00) == 1u << 25);
    assert(dk_sample_fraction((1u << 25) - 1, 300, (1u << 25) - 1) == 300);
    return 0;
}
