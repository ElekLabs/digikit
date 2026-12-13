/* spiral: see spiral.h. The hits of pass n are the golden points n, n+1, ..., n+density-1 (a window of `density` consecutive points of the sequence frac(j * phi) that slides one point each
 * pass), each placed on a step of the track; two points on one step move the later one to the next free step. So a pass always has exactly `density` hits (up to the length), and
 * the window keeps all its points but one from one pass to the next. */
#include "spiral.h"

/* 2^32 / phi: the golden ratio as a fraction of a 32-bit turn. Unsigned overflow of `j * PHI32` is the fraction. */
#define PHI32 0x9E3779B9u

static int taken(const uint8_t *out, uint32_t step)
{
    return (out[step >> 3] >> (step & 7)) & 1;
}

static void put(uint8_t *out, uint32_t step)
{
    out[step >> 3] = (uint8_t)(out[step >> 3] | (1u << (step & 7)));
}

void spiral_mask(const generator_params *params, uint32_t pass, uint32_t length,
                 uint8_t out[GENERATOR_MASK_BYTES])
{
    uint32_t density = params->density < length ? params->density : length;
    uint32_t offset = params->variant % length;
    for (uint32_t i = 0; i < density; ++i) {
        uint32_t turn = (pass + i) * PHI32;
        /* the step of the point, from the top 16 bits of the turn: no 64-bit product */
        uint32_t step = ((((turn >> 16) * length) >> 16) + offset) % length;
        while (taken(out, step))
            step = (step + 1) % length;
        put(out, step);
    }
}
