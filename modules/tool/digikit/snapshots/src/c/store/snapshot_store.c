/* snapshot_store: see snapshot_store.h. The key `s1` to `s16` holds a version byte and the groups of the snapshot; `ab` holds A, B and the position; `w` and the
   number of a kit holds the way back of that kit. A way back of MORPH can be longer than a setting: then it is in two parts. MORE is set in its slot byte, and the
   second part is under `x` or, with IN_Y, `y` and the kit's number. A new second part takes the key that the saved way back does not name, so the saved pair
   stays whole until one write, that of the first part, takes its place.
   While a way back is in two parts, both keys hold a setting of the one size SPARE (the length of the rest, the rest, then zeros): every later write is over a
   setting of its own size, which a full project takes (G of rules/rules.h). */
#include "snapshot_store.h"

#include <dk/core/status.h>
#include <dk/core/text.h>

#include "../way_back/way_back_code.h"

#define VERSION 1u
/* The model test builds the store with small parts, so that it meets a way back of two parts too; the product builds with these. */
#ifndef SNAPSHOT_STORE_SETTING
#define SNAPSHOT_STORE_SETTING 1024u /* the most bytes of one setting */
#endif
#ifndef SNAPSHOT_STORE_PART
#define SNAPSHOT_STORE_PART SNAPSHOT_STORE_SETTING
#endif
#define PART SNAPSHOT_STORE_PART /* the bytes of the first of two parts */
#define MORE 0x40u               /* in the slot byte of a way back: there is a second part */
#define IN_Y 0x20u               /* with MORE: it is in `y`, not in `x` */
#define REST 2u                  /* in a second part: the bytes of the length that is in front */
#define SPARE                                                                                      \
    (WAY_BACK_MAX - PART +                                                                         \
     REST) /* the size of each second part: what the largest way back leaves over */

_Static_assert(PART <= SNAPSHOT_STORE_SETTING && SPARE <= SNAPSHOT_STORE_SETTING,
               "a part is one setting");

/* One buffer for all the reads and writes: the UI task. A second part lies at PART. */
static uint8_t bytes[PART + SPARE];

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

/* The first part of the way back of `kit` in `bytes`: as `read_key`; in `second` the letter of the key of its second part, 0 for none. */
static int32_t read_first_part(const snapshots_calls *calls, uint32_t kit, char *second)
{
    char key[12];
    const int32_t n = read_key(calls, key_of('w', kit, key));
    *second = n == (int32_t)PART && (bytes[1] & MORE) ? (bytes[1] & IN_Y) ? 'y' : 'x' : 0;
    return n;
}

/* The two parts of the way back of `kit` in `bytes`: their length, 0 for none, or the status. */
static int32_t read_way_back(const snapshots_calls *calls, uint32_t kit)
{
    char key[12], second;
    const int32_t n = read_first_part(calls, kit, &second);
    if (!second)
        return n;
    bytes[1] &= (uint8_t)~(MORE | IN_Y);
    const int32_t got = calls->load(key_of(second, kit, key), bytes + PART, SPARE);
    if (got < 0)
        return got;
    const uint32_t rest = (uint32_t)bytes[PART] << 8 | bytes[PART + 1u];
    if (got != (int32_t)SPARE || rest > SPARE - REST)
        return DK_E_SET_VALUE;
    for (uint32_t i = 0; i < rest; i++)
        bytes[PART + i] = bytes[PART + REST + i];
    return (int32_t)(PART + rest);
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

/* Removes both second parts: no saved way back names one. Every write of a way back that is not in two parts does it, so a removal that was refused or cut off
   is made good by the next one; until then the setting is read by no one. */
static void drop_seconds(const snapshots_calls *calls, uint32_t kit)
{
    char key[12];
    drop_key(calls, key_of('x', kit, key));
    drop_key(calls, key_of('y', kit, key));
}

/* Makes the second part of the `n` bytes of a way back: the length of what is past the first part, those bytes, then zeros to SPARE. */
static void make_second(uint32_t n)
{
    const uint32_t rest = n - PART;
    for (uint32_t i = rest; i-- > 0;)
        bytes[PART + REST + i] = bytes[PART + i];
    bytes[PART] = (uint8_t)(rest >> 8);
    bytes[PART + 1u] = (uint8_t)rest;
    for (uint32_t i = REST + rest; i < SPARE; i++)
        bytes[PART + i] = 0;
}

/* Keeps the `n` bytes of `bytes` in two parts. `old`: the key of the saved second part, 0 for none; then the room for both keys is taken first. A refusal leaves
   the saved way back as it was, and no room that it did not have. */
static int32_t keep_two(const snapshots_calls *calls, uint32_t kit, char old, uint32_t n)
{
    char key[12];
    const char second = old == 'x' ? 'y' : 'x';
    make_second(n);
    int32_t r = old ? 0 : calls->save(key_of('y', kit, key), bytes + PART, SPARE);
    if (r == 0)
        r = calls->save(key_of(second, kit, key), bytes + PART, SPARE);
    if (r == 0) {
        bytes[1] |= (uint8_t)(second == 'y' ? MORE | IN_Y : MORE);
        r = calls->save(key_of('w', kit, key), bytes, PART);
    }
    if (r != 0 && !old)
        drop_seconds(calls, kit);
    return r;
}

int32_t snapshot_store_keep_way_back(const snapshots_calls *calls, uint32_t kit,
                                     const way_back *back)
{
    char key[12], old;
    if (way_back_empty(back)) {
        const int32_t r = drop_key(calls, key_of('w', kit, key));
        if (r == 0)
            drop_seconds(calls, kit);
        return r;
    }
    const int32_t read = read_first_part(calls, kit, &old);
    if (read < 0)
        return read;
    const uint32_t n = way_back_put(back, bytes);
    if (n > PART)
        return keep_two(calls, kit, old, n);
    const int32_t r = calls->save(key_of('w', kit, key), bytes, n);
    if (r == 0)
        drop_seconds(calls, kit);
    return r;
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
