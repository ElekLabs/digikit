/* way_back: see way_back.h. */
#include "way_back.h"

#include <dk/core/bytes.h>

#define VERSION 1u

void way_back_clear(way_back *back)
{
    back->slot = 0;
    back->kit = 0;
    knob_list_clear(&back->knobs);
}

uint32_t way_back_put(const way_back *back, uint8_t *out, uint32_t size)
{
    static uint8_t groups[KNOB_CODE_MAX];
    const uint32_t n = knob_code_put(&back->knobs, 1, groups);
    if (WAY_BACK_HEAD + n > size)
        return 0;
    out[0] = VERSION;
    out[1] = back->slot;
    dk_bytes_put32(out + 2, back->kit);
    out[6] = (uint8_t)(n >> 8);
    out[7] = (uint8_t)n;
    for (uint32_t i = 0; i < size - WAY_BACK_HEAD; i++)
        out[WAY_BACK_HEAD + i] = i < n ? groups[i] : 0;
    return size;
}

int way_back_get(const uint8_t *in, uint32_t len, way_back *back)
{
    way_back_clear(back);
    if (len < WAY_BACK_HEAD || in[0] != VERSION || in[1] > 16)
        return -1;
    const uint32_t n = (uint32_t)in[6] << 8 | in[7];
    if (n > len - WAY_BACK_HEAD || knob_code_get(in + WAY_BACK_HEAD, n, 1, &back->knobs) != 0)
        return -1;
    back->slot = in[1];
    back->kit = dk_bytes_get32(in + 2);
    return 0;
}
