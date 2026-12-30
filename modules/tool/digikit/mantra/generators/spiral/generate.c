/* spiral: each pass plays `density` steps spread evenly, like a Euclidean rhythm.
 * The spread moves by the golden ratio each pass: one hit moves, and passes do not repeat.
 * `offset` rotates the pattern.
 * Pass n uses the points n to n + density - 1 of the sequence frac(j * phi).
 * Two points on one step put the later one on the next free step. */
#include "generator.h"
#include "spiral_params.h"

/* 2^32 / phi: the golden ratio as a part of a 32-bit turn. `j * phi32` overflows to the
 * fraction. */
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
        /* The top 16 bits of the turn give the step, with no 64-bit product. */
        uint32_t step = ((((turn >> 16) * length) >> 16) + offset) % length;
        while (taken(mask, step))
            step = (step + 1) % length;
        put(mask, step);
    }
}
