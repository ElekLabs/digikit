/* spiral: the golden-ratio generator. Each pass plays `density` steps spread as evenly as a Euclidean rhythm, but the spread slides by the golden ratio from pass to pass, so a pass is a near-copy
 * of the one before with one hit displaced, and the sequence of passes never repeats exactly. `offset` turns the pattern by that many steps. The hits of pass n are the golden points
 * n, n+1, ..., n+density-1 (a window of `density` consecutive points of the sequence frac(j * phi) that slides one point each pass), each placed on a step of the track; two points on
 * one step move the later one to the next free step. So a pass always has exactly `density` hits (up to the length), and the window keeps all its points but one from one pass to the next. */
#include "generator.h"
#include "spiral_params.h"

/* 2^32 / phi: the golden ratio as a fraction of a 32-bit turn. Unsigned overflow of `j * phi32` is the fraction. */
static const uint32_t phi32 = 0x9E3779B9u;

static int taken(const uint8_t *mask, uint32_t step)
{
    return (mask[step >> 3] >> (step & 7)) & 1;
}

static void put(uint8_t *mask, uint32_t step)
{
    mask[step >> 3] = (uint8_t)(mask[step >> 3] | (1u << (step & 7)));
}

void generate(const spiral_params *p, const dk_generator_inputs *in, uint8_t mask[16])
{
    uint32_t length = in->length;
    uint32_t density = (uint32_t)p->density < length ? (uint32_t)p->density : length;
    uint32_t offset = (uint32_t)p->offset % length;
    for (uint32_t i = 0; i < density; ++i) {
        uint32_t turn = (in->pass + i) * phi32;
        /* the step of the point, from the top 16 bits of the turn: no 64-bit product */
        uint32_t step = ((((turn >> 16) * length) >> 16) + offset) % length;
        while (taken(mask, step))
            step = (step + 1) % length;
        put(mask, step);
    }
}
