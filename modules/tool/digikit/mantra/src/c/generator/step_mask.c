/* step_mask: see step_mask.h. */
#include "step_mask.h"

void step_mask_play_past_length(uint32_t length, uint8_t mask[GENERATOR_MASK_BYTES])
{
    for (uint32_t s = length; s < GENERATOR_MAX_STEPS; ++s)
        mask[s >> 3] = (uint8_t)(mask[s >> 3] | (1u << (s & 7)));
}

void step_mask_all(uint8_t out[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        out[b] = 0xff;
}

void step_mask_copy(uint8_t to[GENERATOR_MASK_BYTES], const uint8_t from[GENERATOR_MASK_BYTES])
{
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        to[b] = from[b];
}
