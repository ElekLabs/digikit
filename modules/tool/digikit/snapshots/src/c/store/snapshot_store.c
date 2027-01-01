/* snapshot_store: see snapshot_store.h. The key `s1` to `s16` holds a version byte and the groups of the snapshot; `ab` holds A, B and the position; `w` and the
   number of a kit holds the way back of that kit. A way back of MORPH can be longer than a setting: then MORE is set in its slot byte and `x` and the kit's
   number hold the rest. */
#include "snapshot_store.h"

#include <dk/core/status.h>
#include <dk/core/text.h>

#include "../way_back/way_back_code.h"

#define VERSION 1u
#define PART 1024u /* the most bytes of one setting */
#define MORE 0x40u /* in the slot byte of a way back: there is a second part */

/* One buffer for all the reads and writes: the UI task */
static uint8_t bytes[WAY_BACK_MAX];

/* The letter and the number, as a key: `out` holds 12. */
static const char *key_of(char letter, uint32_t number, char out[12])
{
    out[0] = letter;
    dk_text_utoa(out + 1, number);
    return out;
}

/* The bytes of a key: their number, 0 for none, or the status. */
static int32_t read_key(const snapshots_calls *calls, const char *key)
{
    const int32_t n = calls->load(key, bytes, sizeof bytes);
    return n == DK_E_SET_NOKEY ? 0 : n;
}

int32_t snapshot_store_load(const snapshots_calls *calls, uint8_t slot, knob_list *list)
{
    char key[12];
    const int32_t n = read_key(calls, key_of('s', slot, key));
    knob_list_clear(list);
    if (n <= 0)
        return n;
    if (bytes[0] == VERSION && knob_code_get(bytes + 1, (uint32_t)n - 1u, 0, list) == 0 &&
        list->count <= SNAPSHOT_KNOBS)
        return 0;
    knob_list_clear(list);
    return DK_E_SET_VALUE;
}

int32_t snapshot_store_keep(const snapshots_calls *calls, uint8_t slot, const knob_list *list)
{
    char key[12];
    bytes[0] = VERSION;
    const uint32_t n = 1u + knob_code_put(list, 0, bytes + 1);
    return calls->save(key_of('s', slot, key), bytes, n);
}

int32_t snapshot_store_ends(const snapshots_calls *calls, snapshot_ends *ends)
{
    const int32_t n = read_key(calls, "ab");
    *ends = (snapshot_ends){0, 0, 0};
    if (n <= 0)
        return n;
    if (n != 5 || bytes[0] != VERSION || bytes[1] > SNAPSHOTS || bytes[2] > SNAPSHOTS)
        return DK_E_SET_VALUE;
    *ends = (snapshot_ends){bytes[1], bytes[2], (uint16_t)(bytes[3] << 8 | bytes[4])};
    return 0;
}

int32_t snapshot_store_keep_ends(const snapshots_calls *calls, const snapshot_ends *ends)
{
    const uint8_t out[5] = {VERSION, ends->a, ends->b, (uint8_t)(ends->position >> 8),
                            (uint8_t)ends->position};
    return calls->save("ab", out, sizeof out);
}

/* The two parts of the way back of `kit` in `bytes`: their length, 0 for none, or the status. */
static int32_t read_way_back(const snapshots_calls *calls, uint32_t kit)
{
    char key[12];
    const int32_t n = read_key(calls, key_of('w', kit, key));
    if (n != (int32_t)PART || !(bytes[1] & MORE))
        return n;
    bytes[1] &= (uint8_t)~MORE;
    const int32_t rest = calls->load(key_of('x', kit, key), bytes + PART, sizeof bytes - PART);
    return rest < 0 ? rest : n + rest;
}

int32_t snapshot_store_way_back(const snapshots_calls *calls, uint32_t kit, way_back *back)
{
    const int32_t n = read_way_back(calls, kit);
    way_back_clear(back);
    if (n <= 0)
        return n;
    return way_back_get(bytes, (uint32_t)n, back) != 0 ? DK_E_SET_VALUE : 0;
}

/* 0, also when there was none. */
static int32_t drop_key(const snapshots_calls *calls, const char *key)
{
    const int32_t r = calls->remove(key);
    return r == DK_E_SET_NOKEY ? 0 : r;
}

int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, uint32_t kit,
                                     const way_back *back)
{
    char key[12];
    if (way_back_empty(back)) {
        const int32_t r = drop_key(calls, key_of('w', kit, key));
        /* a second part that stays is read by no one */
        if (r == 0)
            drop_key(calls, key_of('x', kit, key));
        return r;
    }
    const uint32_t n = way_back_put(back, bytes);
    if (n > PART) {
        /* the second part first: a project that refuses it keeps the way back that it had */
        const int32_t r = calls->save(key_of('x', kit, key), bytes + PART, n - PART);
        if (r != 0)
            return r;
        bytes[1] |= MORE;
    }
    return calls->save(key_of('w', kit, key), bytes, n > PART ? PART : n);
}

/* A number of the first `n` of `bytes`, never 0. */
static uint32_t hash(uint32_t n)
{
    uint32_t stamp = 2166136261u; /* FNV-1a */
    for (uint32_t i = 0; i < n; i++)
        stamp = (stamp ^ bytes[i]) * 16777619u;
    return stamp ? stamp : 1u;
}

int32_t snapshot_store_clear(const snapshots_calls *calls, uint8_t slot)
{
    char key[12];
    const int32_t r = calls->remove(key_of('s', slot, key));
    return r == DK_E_SET_NOKEY ? 0 : r;
}

int32_t snapshot_store_mark(const snapshots_calls *calls, uint8_t slot, uint32_t *mark)
{
    char key[12];
    const int32_t n = read_key(calls, key_of('s', slot, key));
    *mark = n > 0 ? hash((uint32_t)n) : 0u;
    return n < 0 ? n : 0;
}

uint32_t snapshot_store_stamp(const way_back *back)
{
    return way_back_empty(back) ? 0 : hash(way_back_put(back, bytes));
}
