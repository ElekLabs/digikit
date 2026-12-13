/* generators: see generators.h. */
#include "generators.h"

#include "gravity.h"
#include "spiral.h"

static const generator table[GENERATORS_COUNT] = {
    [GENERATOR_SPIRAL] = {"spiral", SPIRAL_VARIANTS, spiral_mask},
    [GENERATOR_GRAVITY] = {"gravity", GRAVITY_MAPS, gravity_mask},
};

const generator *generators_find(uint32_t id)
{
    return id < GENERATORS_COUNT ? &table[id] : 0;
}

void generators_mask(const generator *g, const generator_params *params, uint32_t pass,
                     uint32_t length, uint8_t out[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = 0;
    if (length > GENERATOR_MAX_STEPS)
        length = GENERATOR_MAX_STEPS;
    if (length > 0)
        g->mask(params, pass, length, out);
    for (uint32_t s = length; s < GENERATOR_MAX_STEPS; ++s)
        out[s >> 3] = (uint8_t)(out[s >> 3] | (1u << (s & 7)));
}

uint32_t generators_count(void)
{
    return GENERATORS_COUNT;
}
