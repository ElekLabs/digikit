/* way_back: see way_back.h. */
#include "way_back.h"

#define VERSION 1u

void way_back_clear(way_back *back)
{
    back->slot = 0;
    knob_list_clear(&back->knobs);
}

uint32_t way_back_put(const way_back *back, uint8_t *out)
{
    out[0] = VERSION;
    out[1] = back->slot;
    return WAY_BACK_HEAD + knob_code_put(&back->knobs, 1, out + WAY_BACK_HEAD);
}

int way_back_get(const uint8_t *in, uint32_t len, way_back *back)
{
    way_back_clear(back);
    if (len < WAY_BACK_HEAD || in[0] != VERSION || in[1] > 16 ||
        knob_code_get(in + WAY_BACK_HEAD, len - WAY_BACK_HEAD, 1, &back->knobs) != 0)
        return -1;
    back->slot = in[1];
    return 0;
}
