/* morph_blend: see morph_blend.h. */
#include "morph_blend.h"

int16_t morph_number(int16_t at_a, int16_t at_b, int32_t position)
{
    /* at most 65535 * 32512, which 32 bits hold with their sign; rounded to the nearest */
    const int32_t part = ((int32_t)at_b - at_a) * position;
    return (int16_t)(at_a + (part + (part < 0 ? -MORPH_END / 2 : MORPH_END / 2)) / MORPH_END);
}

int morph_choice_is_b(int32_t position, int was_b)
{
    if (was_b < 0)
        return position >= MORPH_MIDDLE;
    return position >= MORPH_MIDDLE + (was_b ? -MORPH_DEAD_ZONE : MORPH_DEAD_ZONE);
}
