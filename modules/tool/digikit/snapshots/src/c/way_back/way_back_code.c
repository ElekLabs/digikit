/* way_back_code: see way_back_code.h. */
#include "way_back_code.h"

#define VERSION 1u
#define EDIT_BIT 0x80u /* in the byte of the slot */

static uint32_t left_bytes(uint8_t slot)
{
    return slot == WAY_BACK_MORPH ? WAY_BACK_LEFT : 0u;
}

uint32_t way_back_put(const way_back *back, uint8_t *out)
{
    const uint32_t left = left_bytes(back->slot);
    out[0] = VERSION;
    out[1] = (uint8_t)(back->slot | (back->edit ? EDIT_BIT : 0u));
    for (uint32_t i = 0; i < left; i++)
        out[WAY_BACK_HEAD + i] = 0;
    for (uint32_t i = 0; left && i < back->knobs.count; i++)
        if (back->knobs.knobs[i].left)
            out[WAY_BACK_HEAD + i / 8u] |= (uint8_t)(1u << (i % 8u));
    return WAY_BACK_HEAD + left + knob_code_put(&back->knobs, 1, out + WAY_BACK_HEAD + left);
}

int way_back_get(const uint8_t *in, uint32_t len, way_back *back)
{
    way_back_clear(back);
    if (len < WAY_BACK_HEAD || in[0] != VERSION || (in[1] & ~EDIT_BIT) > WAY_BACK_MORPH)
        return -1;
    const uint8_t slot = (uint8_t)(in[1] & ~EDIT_BIT);
    const uint32_t head = WAY_BACK_HEAD + left_bytes(slot);
    back->slot = slot;
    if (len < head || knob_code_get(in + head, len - head, 1, &back->knobs) != 0 ||
        back->knobs.count > way_back_room(back)) {
        way_back_clear(back);
        return -1;
    }
    back->edit = (in[1] & EDIT_BIT) != 0;
    for (uint32_t i = 0; head > WAY_BACK_HEAD && i < back->knobs.count; i++)
        back->knobs.knobs[i].left = (in[WAY_BACK_HEAD + i / 8u] >> (i % 8u)) & 1u;
    return 0;
}
