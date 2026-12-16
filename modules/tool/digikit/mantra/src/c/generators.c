/* generators: see generators.h. */
#include "generators.h"

/* The name of the generator of each value of the choice. */
static const char *const names[GENERATORS_COUNT] = {
    [GENERATOR_SPIRAL] = "spiral",
    [GENERATOR_GRAVITY] = "gravity",
};

static int same(const char *a, const char *b)
{
    while (*a && *a == *b) {
        ++a;
        ++b;
    }
    return *a == *b;
}

const dk_generator_info *generators_find(uint32_t id)
{
    if (id >= GENERATORS_COUNT)
        return 0;
    for (uint32_t i = 0; i < dk_generators_count; ++i) {
        if (same(dk_generators[i].name, names[id]))
            return &dk_generators[i];
    }
    return 0;
}

void generators_mask(const dk_generator_info *g, const int32_t values[4], uint32_t pass,
                     uint32_t length, uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = 0;
    if (length > GENERATOR_MAX_STEPS)
        length = GENERATOR_MAX_STEPS;
    if (length > 0) {
        const dk_generator_inputs in = {pass, length, track};
        g->run(values, &in, out);
    }
    for (uint32_t s = length; s < GENERATOR_MAX_STEPS; ++s)
        out[s >> 3] = (uint8_t)(out[s >> 3] | (1u << (s & 7)));
}
