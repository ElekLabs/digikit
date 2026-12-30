#include <stdio.h>
#include <string.h>
#include "cf/pool_core.h"
#define BASE 0x8422b9c8u
int main(void)
{
    dkpool_handle h;
    static uint32_t keys[SP_SLOTS * SP_KEY_WORDS];
    static uint8_t busy[SP_SLOTS];
    uint32_t rec[SP_REC_BYTES / 4 * 2];
    uint32_t s;
    memset(keys, 0xff, sizeof keys);

    printf("nw32 %x %x %x\n", sp_nw32(BASE), sp_nw32(0x7ffffffc), sp_nw32(BASE + 2));
    /* mono, 1000 frames: P = 2000, F = 2080, A = align_up(P + 96, 8192) = 8192 */
    {
        int g = sp_geometry(BASE, 0x10000, 8192, 0, 2000, 2080, &h);
        printf("mono %d %x %x %u %u %u\n", g, h.base_l, h.base_r, h.frames, h.rate, h.channels);
    }
    /* stereo, 1000 frames: P = 4000, F = 4080, A = 8192 */
    {
        int g = sp_geometry(BASE, 0x10000, 8192, 1, 4000, 4080, &h);
        printf("stereo %d %x %x %u %u %u\n", g, h.base_l, h.base_r, h.frames, h.rate, h.channels);
    }
    /* a Transfer-like file without the trailer: F = 64 + P */
    {
        int g = sp_geometry(BASE, 0x10000, 8192, 0, 2000, 2064, &h);
        printf("notrailer %d %u\n", g, h.frames);
    }
    printf(
        "bad %d %d %d %d %d %d\n",
        sp_geometry(BASE, 0x10000, 8192, 1, 4002, 4082, &h),      /* P not a whole stereo frame */
        sp_geometry(BASE, 0x10000, 8192, 0, 0, 80, &h),           /* no PCM */
        sp_geometry(BASE, 0x10000, 8192, 0, 9000, 9000 + 80, &h), /* plane larger than the extent */
        sp_geometry(BASE, 0x10000, 8192, 1, 8160, 8160 + 80,
                    &h), /* stereo planes overlap the right plane's start */
        sp_geometry(BASE, 0x10000, 8192, 0, 2000, 2000 + 64 - 2, &h), /* P larger than the file */
        sp_geometry(BASE, 0x10000, 8192, 0, 8130, 8130 + 64,
                    &h)); /* mono PCM does not fit the extent */

    /* block offsets outside [bias, limit) or an extent past the limit */
    printf("bounds %d %d %d %d %d\n", sp_geometry(BASE, 0x3ff, 8192, 0, 2000, 2080, &h),
           sp_geometry(BASE, 0x400, 8192, 0, 2000, 2080, &h),
           sp_geometry(BASE, SP_POOL_LIMIT, 8192, 0, 2000, 2080, &h),
           sp_geometry(BASE, SP_POOL_LIMIT - 8191u, 8192, 0, 2000, 2080, &h),
           sp_geometry(BASE, SP_POOL_LIMIT - 8192u, 8192, 0, 2000, 2080, &h));
    /* edges: the smallest valid block, the top block with the real DT2 pool base, and the last word of the NW32 alias */
    {
        uint32_t top = SP_POOL_LIMIT - 8192u;
        int a = sp_geometry(BASE, SP_NATIVE_BLOCK_BIAS, 8192, 0, 2000, 2080, &h);
        printf("edge_min %d %x\n", a, h.base_l);
        a = sp_geometry(BASE, top, 8192, 1, 4000, 4080, &h);
        printf("edge_top %d %x %x\n", a, h.base_l, h.base_r);
        /* a pool base that puts the right plane's start on the last aligned byte of the alias, then one word past it */
        uint32_t last = SP_DDR_PHYS_END - 4u - (top - SP_NATIVE_BLOCK_BIAS + 4096u + 32u);
        a = sp_geometry(last, top, 8192, 1, 4000, 4080, &h);
        printf("edge_alias %d %x\n", a, h.base_r);
        a = sp_geometry(last + 4u, top, 8192, 1, 4000, 4080, &h);
        printf("edge_past %d %x\n", a, h.base_r);
    }
    s = sp_pick_slot(0x3f0, keys, busy);
    printf("pick0 %x\n", s);
    busy[0x3ff] = 1;
    keys[0x3fe * SP_KEY_WORDS] = 7; /* a stock slot */
    printf("pick1 %x\n", sp_pick_slot(0x3f0, keys, busy));
    for (s = 0x3f0; s < 0x400; s++)
        busy[s] = 1;
    printf("pick2 %x\n", sp_pick_slot(0x3f0, keys, busy));
    memset(busy, 0, sizeof busy);
    for (s = 0x381; s < 0x400; s++)
        busy[s] = 1;
    printf("pick3 %x\n",
           sp_pick_slot(0x380, keys, busy)); /* 0x380 is never a slot: (slot & 0x7f) == 0 */
    printf("pick4 %x\n", sp_pick_slot(0, keys, busy));
    printf("lost %d %d\n", sp_slot_lost(keys, 0x3fe), sp_slot_lost(keys, 0x3fd));

    memset(rec, 0, sizeof rec);
    rec[SP_REC_BLOCK / 4] = 0x10000;
    rec[SP_REC_EXTENT / 4] = 0x8000;
    rec[(SP_REC_BYTES + SP_REC_BLOCK) / 4] = 0x20000;
    rec[(SP_REC_BYTES + SP_REC_EXTENT) / 4] = 0x4000;
    printf("free %u %u\n", sp_free_frames(rec, rec + SP_REC_BYTES / 4 * 2),
           sp_free_frames(rec, rec));
    {
        uint32_t rel;
        int32_t r0 = sp_finish(0, 0, &rel);
        printf("finish %d %u", r0, rel);
        r0 = sp_finish(DKPOOL_E_POOL, 0, &rel);
        printf(" %d %u", r0, rel);
        r0 = sp_finish(0, 1, &rel); /* cancelled, but it loaded: report lost, release the slot */
        printf(" %d %u", r0, rel);
        r0 = sp_finish(DKPOOL_E_LOST, 1, &rel); /* cancelled before it started */
        printf(" %d %u", r0, rel);
        r0 = sp_finish(
            DKPOOL_E_READ, 1,
            &rel); /* cancelled and it failed anyway: the real error, nothing to release */
        printf(" %d %u\n", r0, rel);
    }
    /* a slot the project loaded: describe it from the tables alone */
    {
        static uint32_t k2[SP_SLOTS * SP_KEY_WORDS];
        static int32_t map[SP_SLOTS];
        static uint8_t st[SP_SLOTS];
        uint32_t recs[SP_REC_BYTES / 4 * 2];
        int d0, d1, d2, d3, d4;
        uint32_t tok;
        memset(k2, 0xff, sizeof k2);
        memset(recs, 0, sizeof recs);
        recs[SP_REC_BYTES / 4 + SP_REC_BLOCK / 4] = 0x10000; /* record 1: block, extent */
        recs[SP_REC_BYTES / 4 + SP_REC_EXTENT / 4] = 8192;
        map[0x81] = 1;
        k2[0x81 * SP_KEY_WORDS + 0] = 0x1234;
        k2[0x81 * SP_KEY_WORDS + 1] = 0x5678;
        k2[0x81 * SP_KEY_WORDS + 2] = 4000 + 80; /* a stereo file of 1000 frames with its trailer */
        k2[0x81 * SP_KEY_WORDS + 3] = 9;
        st[0x81] = 1;
        d0 = sp_describe_stock(BASE, k2, map, recs, recs + SP_REC_BYTES / 4 * 2, st, 0x81, &h);
        tok = h.token;
        printf("stock %d %x %x %u %u %x %d\n", d0, h.base_l, h.base_r, h.frames, h.channels, h.id,
               tok != 0 && (tok & 1u));
        k2[0x81 * SP_KEY_WORDS + 2] = 4000 + 64; /* the same without the trailer: 8 frames short */
        d1 = sp_describe_stock(BASE, k2, map, recs, recs + SP_REC_BYTES / 4 * 2, st, 0x81, &h);
        printf("stocknotrailer %d %u %d\n", d1, h.frames, h.token != tok);
        d2 = sp_describe_stock(BASE, k2, map, recs, recs + SP_REC_BYTES / 4 * 2, st, 0x82, &h); /* free */
        d3 = sp_describe_stock(BASE, k2, map, recs, recs + SP_REC_BYTES / 4 * 2, st, 0x80, &h); /* bank index 0 */
        map[0x81] = 5;                                                                          /* no such record */
        d4 = sp_describe_stock(BASE, k2, map, recs, recs + SP_REC_BYTES / 4 * 2, st, 0x81, &h);
        printf("stockbad %d %d %d\n", d2, d3, d4);
    }
    return 0;
}
