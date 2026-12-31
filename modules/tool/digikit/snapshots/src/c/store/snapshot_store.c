/* snapshot_store: see snapshot_store.h. The key `s1` to `s16` holds a version byte and the groups of the snapshot; `w` and the number of a kit holds the way back
   of that kit. */
#include "snapshot_store.h"

#include <dk/core/status.h>

#include "../way_back/way_back_code.h"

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

/* The bytes of a key: their number, 0 for none, or the status. */
static int32_t read(const snapshots_calls *calls, const char *key)
{
    const int32_t n = calls->load(key, bytes, sizeof bytes);
    return n == DK_E_SET_NOKEY ? 0 : n;
}

int32_t snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list)
{
    char key[12];
    const int32_t n = read(calls, key_of('s', slot, key));
    knob_list_clear(list);
    if (n <= 0)
        return n;
    return bytes[0] != VERSION || knob_code_get(bytes + 1, (uint32_t)n - 1u, 0, list) != 0
               ? DK_E_SET_VALUE
               : 0;
}

int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list)
{
    char key[12];
    bytes[0] = VERSION;
    const uint32_t n = 1u + knob_code_put(list, 0, bytes + 1);
    return calls->save(key_of('s', slot, key), bytes, n);
}

int32_t snapshot_store_way_back(const snapshots_calls *calls, uint32_t kit, way_back *back)
{
    char key[12];
    const int32_t n = read(calls, key_of('w', kit, key));
    way_back_clear(back);
    if (n <= 0)
        return n;
    return way_back_get(bytes, (uint32_t)n, back) != 0 ? DK_E_SET_VALUE : 0;
}

int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, uint32_t kit,
                                     const way_back *back)
{
    char key[12];
    key_of('w', kit, key);
    if (way_back_empty(back)) {
        const int32_t r = calls->remove(key);
        return r == DK_E_SET_NOKEY ? 0 : r;
    }
    return calls->save(key, bytes, way_back_put(back, bytes));
}

uint32_t snapshot_store_stamp(const way_back *back)
{
    if (way_back_empty(back))
        return 0;
    const uint32_t n = way_back_put(back, bytes);
    uint32_t stamp = 2166136261u; /* FNV-1a */
    for (uint32_t i = 0; i < n; i++)
        stamp = (stamp ^ bytes[i]) * 16777619u;
    return stamp ? stamp : 1u;
}
