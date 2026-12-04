/* core/voice-pool: the note list of a step (notes.h). Read straight from the pool; written whole through the stock list writer (it frees the old
   entries, links new ones and tells the pattern the step changed), after a check that the pool has the entries: the stock writer would cut the
   list where the pool runs out. */
#include <stdint.h>

#include "notes.h"

#pragma GCC optimize("no-jump-tables", "no-tree-loop-distribute-patterns")

/* Anchors (module.toml [object.externs]). */
extern void vp_pool_write(void *pool, uint32_t track, int32_t step, const void *vec);

#define TR_POOL 0x30  /* the track object: its note pool object */
#define TR_TRACK 0x3c /* its track number */
#define VT_BASE 0x28  /* the pool object's getter of its memory */

uint32_t vp_nl_stats[4];

typedef void *(*getter)(void *);

uint8_t *nl_pool(void *track)
{
    void *pool = *(void **)((uint8_t *)track + TR_POOL);
    if (!pool)
        return 0;
    return (uint8_t *)(*(getter *)(*(uint8_t **)pool + VT_BASE))(pool);
}

uint32_t nl_track(void *track)
{
    return *(uint32_t *)((uint8_t *)track + TR_TRACK);
}

static inline int16_t link_of(const uint8_t *p, int32_t i)
{
    return *(const int16_t *)(p + NL_LINK + 2 * i);
}

uint32_t nl_read(void *track, int32_t step, nl_elem *out, uint32_t max)
{
    const uint8_t *p = nl_pool(track);
    uint32_t t = nl_track(track), n = 0;
    if (!p || t > 15 || step < 0 || step > 127)
        return 0;
    int32_t i = *(const int16_t *)(p + NL_HEAD + 2 * (128 * t + (uint32_t)step));
    for (uint32_t guard = 0; i >= 0 && i < NL_ENTRIES && n < max && guard < NL_ENTRIES; guard++) {
        const uint8_t *e = p + 6 * i;
        out[n].note = e[2];
        out[n].vel = e[3];
        out[n].len = e[4];
        out[n].micro = e[5];
        n++;
        i = link_of(p, i);
    }
    return n;
}

/* Entries of the list of (t, step) now. */
static uint32_t count(const uint8_t *p, uint32_t t, int32_t step)
{
    uint32_t n = 0;
    int32_t i = *(const int16_t *)(p + NL_HEAD + 2 * (128 * t + (uint32_t)step));
    while (i >= 0 && i < NL_ENTRIES && n < NL_ENTRIES) {
        n++;
        i = link_of(p, i);
    }
    return n;
}

/* At least `need` free entries? */
static int has_free(const uint8_t *p, uint32_t need)
{
    const uint32_t *bits = (const uint32_t *)(p + NL_FREE);
    uint32_t n = 0;
    for (uint32_t w = 0; w < NL_ENTRIES / 32 && n < need; w++)
        for (uint32_t v = bits[w]; v && n < need; v &= v - 1)
            n++;
    return n >= need;
}

int nl_write(void *track, int32_t step, const nl_elem *e, uint32_t n)
{
    uint8_t *p = nl_pool(track);
    uint32_t t = nl_track(track);
    if (!p || t > 15 || step < 0 || step > 127)
        return -1;
    uint32_t old = count(p, t, step);
    if (n > old && !has_free(p, n - old))
        return -1;
    const nl_elem *vec[3] = {e, e + n, e + n};
    vp_pool_write(*(void **)((uint8_t *)track + TR_POOL), t, step, vec);
    return 0;
}

void nl_add(void *track, int32_t step, nl_elem *l, uint32_t n, int32_t note, int32_t vel)
{
    uint8_t v = (uint8_t)(vel < 0 ? 0 : vel > 127 ? 127 : vel);
    if (!n)
        return;
    if (l[0].note == NL_NONE) { /* a trig without NOT1: the note is it */
        l[0].note = (uint8_t)note;
        l[0].vel = v;
    } else if (note == l[0].note) { /* the same note again: its velocity */
        l[0].vel = v;
    } else {
        int32_t rel = note - l[0].note + NL_REL;
        uint32_t k, pad = 0;
        if (rel < 0 || rel > 127) { /* no relative byte for it: dropped */
            vp_nl_stats[1]++;
            nl_write(track, step, l, n);
            return;
        }
        for (k = 1; k < n && l[k].note != (uint8_t)rel; k++)
            if (!pad && l[k].note == NL_NONE)
                pad = k;
        if (k < n) /* already there: its velocity */
            l[k].vel = v;
        else {
            if (!pad && n >= NL_MAX) {
                vp_nl_stats[1]++;
                nl_write(track, step, l, n);
                return;
            }
            k = pad ? pad : n++;
            l[k].note = (uint8_t)rel;
            l[k].vel = v;
            l[k].len = l[0].len;
            l[k].micro = l[0].micro;
            vp_nl_stats[0]++;
        }
    }
    if (nl_write(track, step, l, n) < 0) { /* the pool is full: the list as it was */
        vp_nl_stats[2]++;
        nl_write(track, step, l, n - 1);
    }
}

int nl_set_len(void *track, int32_t step, int32_t note, int32_t len)
{
    static nl_elem l[NL_READ]; /* UI task only; the task's stack is small */
    uint32_t n = nl_read(track, step, l, NL_READ), k;
    if (!n || l[0].note == NL_NONE)
        return 0;
    int32_t rel = note - l[0].note + NL_REL;
    if (note == l[0].note)
        k = 0;
    else
        for (k = 1; k < n && (rel < 0 || rel > 127 || l[k].note != (uint8_t)rel); k++)
            ;
    if (k >= n)
        return 0;
    l[k].len = (uint8_t)len;
    vp_nl_stats[3]++;
    return nl_write(track, step, l, n) == 0;
}
