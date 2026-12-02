/* map_cache.h: one bucket of the onset-map cache (src/map.c keeps 64 of them as files of the digikit store). Pure functions over a
   buffer of 32-bit words: no import, tested on the host (tests/test_map_cache.py).
   A bucket: 'XMAP', the version, the words used (these four included), a sum of the rest; then entries, the most recently used first:
   the sample's hash, its bytes, the frames the list covers, the number of onsets, the onsets. */
#ifndef XFADE_MAP_CACHE_H
#define XFADE_MAP_CACHE_H
#include <stdint.h>

#define XFADE_CACHE_MAGIC 0x584d4150u
#define XFADE_CACHE_VERSION 1u
#define XFADE_CACHE_HEAD 4u
#define XFADE_CACHE_ONSETS 256u /* onsets of an entry at most */

/* An empty bucket. */
void xfade_cache_reset(uint32_t *b);
/* 1 when the `words` words read from a file are a whole bucket of at most `cap` words (magic, version, sum, entries that add up). */
int xfade_cache_valid(const uint32_t *b, uint32_t words, uint32_t cap);
/* The entry of a sample (its covered word; the count and the onsets follow), moved to the front; 0 when the bucket has none. */
const uint32_t *xfade_cache_find(uint32_t *b, uint32_t hash, uint32_t bytes);
/* Put a list at the front (replacing the sample's entry), dropping entries from the end until it fits in `cap` words. Returns the
   entries dropped, or -1 when the list alone does not fit (nothing changes). */
int xfade_cache_put(uint32_t *b, uint32_t cap, uint32_t hash, uint32_t bytes, uint32_t covered,
                    uint32_t count, const uint32_t *onsets);
/* The sum of the bucket as it is now (xfade_cache_seal stores it: a bucket whose sum differs from the stored one has changed). */
uint32_t xfade_cache_sum(const uint32_t *b);
void xfade_cache_seal(uint32_t *b);
#endif
