/* snapshot_store: see snapshot_store.h. The key `s1` to `s16` holds a version byte and the groups of the snapshot; `w` and the number of a kit holds the way back
   of that kit. */
#include "snapshot_store.h"

#include <dk/core/status.h>

#define VERSION 1u

/* One buffer for all the reads and writes: the UI task */
static uint8_t bytes[WAY_BACK_MAX];

/* The letter and the number, as a key: `out` holds 12. */
static const char *key_of(char letter, uint32_t number, char out[12])
{
    char digits[10];
    int n = 0;
    do {
        digits[n++] = (char)('0' + number % 10u);
        number /= 10u;
    } while (number);
    out[0] = letter;
    for (int i = 0; i < n; i++)
        out[1 + i] = digits[n - 1 - i];
    out[1 + n] = 0;
    return out;
}

void snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list, int *broken)
{
    char key[12];
    const int32_t n = calls->load(key_of('s', slot, key), bytes, sizeof bytes);
    knob_list_clear(list);
    *broken = 0;
    if (n <= 0)
        return;
    *broken = bytes[0] != VERSION || knob_code_get(bytes + 1, (uint32_t)n - 1u, 0, list) != 0;
}

int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list)
{
    char key[12];
    bytes[0] = VERSION;
    const uint32_t n = 1u + knob_code_put(list, 0, bytes + 1);
    return calls->save(key_of('s', slot, key), bytes, n);
}

void snapshot_store_way_back(const snapshots_calls *calls, uint32_t kit, way_back *back)
{
    char key[12];
    const int32_t n = calls->load(key_of('w', kit, key), bytes, sizeof bytes);
    if (n <= 0 || way_back_get(bytes, (uint32_t)n, back) != 0)
        way_back_clear(back);
}

int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, uint32_t kit,
                                     const way_back *back)
{
    char key[12];
    key_of('w', kit, key);
    if (!back->knobs.count && !back->edit) {
        const int32_t r = calls->remove(key);
        return r == DK_E_SET_NOKEY ? 0 : r;
    }
    return calls->save(key, bytes, way_back_put(back, bytes));
}
