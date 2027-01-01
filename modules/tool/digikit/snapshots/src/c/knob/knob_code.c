/* knob_code: see knob_code.h. */
#include "knob_code.h"

#include <dk/core/bytes.h>

static uint32_t put_item(uint8_t *out, uint32_t item)
{
    uint32_t n = 0;
    while (item > 0x7f) {
        out[n++] = (uint8_t)(item | 0x80u);
        item >>= 7;
    }
    out[n++] = (uint8_t)item;
    return n;
}

static void put16(uint8_t *out, int16_t v)
{
    out[0] = (uint8_t)((uint16_t)v >> 8);
    out[1] = (uint8_t)v;
}

static int16_t get16(const uint8_t *in)
{
    return (int16_t)(uint16_t)((uint32_t)in[0] << 8 | in[1]);
}

uint32_t knob_code_put(const knob_list *list, int with_before, uint8_t *out)
{
    uint32_t n = 0;
    for (int i = 0; i < list->count;) {
        const knob *first = &list->knobs[i];
        out[n] = first->track;
        dk_bytes_put32(out + n + 1, first->id.module);
        uint8_t *count = &out[n + 5];
        *count = 0;
        n += KNOB_GROUP_BYTES;
        for (; i < list->count && list->knobs[i].track == first->track &&
               list->knobs[i].id.module == first->id.module;
             i++, (*count)++) {
            n += put_item(out + n, list->knobs[i].id.item);
            if (with_before) {
                put16(out + n, list->knobs[i].before);
                n += 2;
            }
            put16(out + n, list->knobs[i].target);
            n += 2;
        }
    }
    return n;
}

/* One variable length from `*at`; -1 when it runs past `len` or past 32 bits. */
static int get_item(const uint8_t *in, uint32_t len, uint32_t *at, uint32_t *item)
{
    *item = 0;
    for (uint32_t shift = 0; shift < 35 && *at < len; shift += 7) {
        const uint8_t byte = in[(*at)++];
        *item |= (uint32_t)(byte & 0x7fu) << shift;
        if (!(byte & 0x80u))
            return 0;
    }
    return -1;
}

static int get_groups(const uint8_t *in, uint32_t len, int with_before, knob_list *list)
{
    const uint32_t values = with_before ? 4u : 2u;
    /* while the knobs come in order, one after the last cannot be there already */
    int in_order = 1;
    for (uint32_t at = 0; at < len;) {
        if (len - at < KNOB_GROUP_BYTES)
            return -1;
        knob one = {{dk_bytes_get32(in + at + 1), 0}, in[at], 0, 0, 0};
        const uint8_t count = in[at + 5];
        at += KNOB_GROUP_BYTES;
        if (!count || count > KNOB_LIST_MAX - list->count)
            return -1;
        for (uint8_t i = 0; i < count; i++) {
            if (get_item(in, len, &at, &one.id.item) != 0 || len - at < values)
                return -1;
            one.before = with_before ? get16(in + at) : 0;
            one.target = get16(in + at + values - 2u);
            at += values;
            /* a knob that is there twice is no list of ours */
            in_order =
                in_order && (!list->count || knob_order(&list->knobs[list->count - 1], &one) < 0);
            if (!in_order && knob_list_find(list, one.id, one.track) >= 0)
                return -1;
            list->knobs[list->count++] = one;
        }
    }
    return 0;
}

int knob_code_get(const uint8_t *in, uint32_t len, int with_before, knob_list *list)
{
    knob_list_clear(list);
    if (get_groups(in, len, with_before, list) == 0)
        return 0;
    knob_list_clear(list);
    return -1;
}
