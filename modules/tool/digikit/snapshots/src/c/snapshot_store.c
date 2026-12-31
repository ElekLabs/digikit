/* snapshot_store: see snapshot_store.h. The key `s1` to `s16` holds a version byte and the groups of the snapshot; `back` holds the way back, padded to its room. */
#include "snapshot_store.h"

#define VERSION 1u
#define BACK "back"

/* One buffer for all the reads and writes: the UI task */
static uint8_t bytes[WAY_BACK_MAX];

static const char *key_of(uint8_t slot, char key[4])
{
    key[0] = 's';
    key[1] = slot >= 10 ? '1' : (char)('0' + slot);
    key[2] = slot >= 10 ? (char)('0' + slot - 10) : 0;
    key[3] = 0;
    return key;
}

void snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list, int *broken)
{
    char key[4];
    const int32_t n = calls->load(key_of(slot, key), bytes, sizeof bytes);
    knob_list_clear(list);
    *broken = 0;
    if (n <= 0)
        return;
    *broken = bytes[0] != VERSION || knob_code_get(bytes + 1, (uint32_t)n - 1u, 0, list) != 0;
}

/* The bytes kept for the way back now. */
static uint32_t room(const snapshots_calls *calls)
{
    const int32_t n = calls->load(BACK, bytes, sizeof bytes);
    return n > 0 ? (uint32_t)n : 0;
}

int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list)
{
    static way_back grown;
    static uint8_t groups[KNOB_CODE_MAX];
    /* a way back of this snapshot holds its knobs and what we wrote */
    const uint32_t need = WAY_BACK_HEAD + knob_code_put(list, 1, groups);
    const uint32_t have = room(calls);
    if (need > have) {
        if (way_back_get(bytes, have, &grown) != 0)
            way_back_clear(&grown);
        way_back_put(&grown, bytes, need);
        const int32_t r = calls->save(BACK, bytes, need);
        if (r != 0)
            return r;
    }
    char key[4];
    bytes[0] = VERSION;
    const uint32_t n = 1u + knob_code_put(list, 0, bytes + 1);
    return calls->save(key_of(slot, key), bytes, n);
}

void snapshot_store_way_back(const snapshots_calls *calls, way_back *back)
{
    const uint32_t n = room(calls);
    if (way_back_get(bytes, n, back) != 0)
        way_back_clear(back);
}

int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, const way_back *back)
{
    static uint8_t groups[KNOB_CODE_MAX];
    const uint32_t need = WAY_BACK_HEAD + knob_code_put(&back->knobs, 1, groups);
    const uint32_t have = room(calls);
    const uint32_t size = need > have ? need : have;
    way_back_put(back, bytes, size);
    return calls->save(BACK, bytes, size);
}
