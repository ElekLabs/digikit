/* map_cache.c: see map_cache.h. */
#include "map_cache.h"

#define HEAD XFADE_CACHE_HEAD
#define ENTRY 4u /* words of an entry before its onsets */

uint32_t xfade_cache_sum(const uint32_t *b)
{
    uint32_t s = 0x9e3779b9u;
    for (uint32_t i = HEAD; i < b[2]; i++)
        s = ((s << 5) | (s >> 27)) ^ b[i];
    return s;
}

void xfade_cache_seal(uint32_t *b)
{
    b[3] = xfade_cache_sum(b);
}

void xfade_cache_reset(uint32_t *b)
{
    b[0] = XFADE_CACHE_MAGIC;
    b[1] = XFADE_CACHE_VERSION;
    b[2] = HEAD;
    xfade_cache_seal(b);
}

int xfade_cache_valid(const uint32_t *b, uint32_t words, uint32_t cap)
{
    uint32_t at = HEAD;
    if (words < HEAD || b[0] != XFADE_CACHE_MAGIC || b[1] != XFADE_CACHE_VERSION || b[2] < HEAD ||
        b[2] > words || b[2] > cap || b[3] != xfade_cache_sum(b))
        return 0;
    while (at < b[2]) {
        if (b[2] - at < ENTRY || b[at + 3] > XFADE_CACHE_ONSETS || b[at + 3] > b[2] - at - ENTRY)
            return 0;
        at += ENTRY + b[at + 3];
    }
    return 1;
}

/* The word of the sample's entry, 0 when there is none. */
static uint32_t entry_of(const uint32_t *b, uint32_t hash, uint32_t bytes)
{
    for (uint32_t at = HEAD; at < b[2]; at += ENTRY + b[at + 3])
        if (b[at] == hash && b[at + 1] == bytes)
            return at;
    return 0;
}

/* Open `n` words at the front (the entries move up). */
static void open_front(uint32_t *b, uint32_t upto, uint32_t n)
{
    for (uint32_t i = upto; i > HEAD; i--)
        b[i - 1 + n] = b[i - 1];
}

const uint32_t *xfade_cache_find(uint32_t *b, uint32_t hash, uint32_t bytes)
{
    uint32_t at = entry_of(b, hash, bytes), n, keep[ENTRY + XFADE_CACHE_ONSETS];
    if (!at)
        return 0;
    n = ENTRY + b[at + 3];
    if (at != HEAD) {
        for (uint32_t i = 0; i < n; i++)
            keep[i] = b[at + i];
        open_front(b, at, n);
        for (uint32_t i = 0; i < n; i++)
            b[HEAD + i] = keep[i];
    }
    return b + HEAD + 2;
}

int xfade_cache_put(uint32_t *b, uint32_t cap, uint32_t hash, uint32_t bytes, uint32_t covered,
                    uint32_t count, const uint32_t *onsets)
{
    uint32_t at = entry_of(b, hash, bytes), n = ENTRY + count;
    int dropped = 0;
    if (count > XFADE_CACHE_ONSETS || cap < HEAD || n > cap - HEAD)
        return -1;
    if (at) { /* the sample's old entry leaves */
        uint32_t old = ENTRY + b[at + 3];
        for (uint32_t i = at + old; i < b[2]; i++)
            b[i - old] = b[i];
        b[2] -= old;
    }
    while (b[2] + n > cap) { /* the least recently used entries leave */
        uint32_t last = HEAD;
        for (uint32_t e = HEAD; e < b[2]; e += ENTRY + b[e + 3])
            last = e;
        b[2] = last;
        dropped++;
    }
    open_front(b, b[2], n);
    b[2] += n;
    b[HEAD] = hash;
    b[HEAD + 1] = bytes;
    b[HEAD + 2] = covered;
    b[HEAD + 3] = count;
    for (uint32_t i = 0; i < count; i++)
        b[HEAD + ENTRY + i] = onsets[i];
    return dropped;
}
