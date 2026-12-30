/* The part of the DT2 sample pool adapter that does not touch the firmware: slot choice, PCM geometry and the free-space figure, on plain
 * data the caller passes in (the stock slot model; the device-neutral address helpers are in pool_nw32.h). tests/patchkit/test_sample_pool_core.py compiles it on the host. Finding 109 and 81 are the sources. */
#ifndef SP_CORE_H
#define SP_CORE_H
#include <stdint.h>
#include "dkrt_pool.h"
#include "cf/pool_nw32.h"

#define SP_SLOTS 0x400u         /* stock sample slots 0 .. 0x3ff */
#define SP_KEY_WORDS 4u         /* key: 16 bytes per slot */
#define SP_KEY_FREE 0xffffffffu /* word 0 of the key of a released or reset slot */
#define SP_REC_BYTES 0x34u      /* record stride of the stock record vector */
#define SP_REC_BLOCK 0x10u      /* record +0x10: pool block offset */
#define SP_REC_EXTENT 0x14u     /* record +0x14: rounded extent A */
#define SP_POOL_LIMIT                                                                              \
    0x19000400u /* the loader's append limit on the block offset space (finding 109 section 2) */

/* The stock loader's block offsets (record +0x10) carry a 1024-byte bias: the DSP slot table starts the PCM 1024 bytes below block + 32
 * (stereo) or block + 64 (mono). Measured once on the DT2 1.17 emulator: stereo block 295936 -> DSP slot start 294944 (= block - 1024 + 32),
 * mono block 295936 -> 294976 (= block - 1024 + 64); the right plane starts extent/2 after the left. The bias is also inside SP_POOL_LIMIT
 * (0x19000400 = 0x19000000 + the bias). Found by lalzart in PR #1356. */
#define SP_NATIVE_BLOCK_BIAS 1024u

/* Fill the handle's planes and frame count for a loaded block (finding 81 "Stereo storage"):
 * block = record +0x10, extent = record +0x14 (A, the loader's own rounded size), pcm = P from the file header (bytes 4..8; the frames
 * come from it, the 16-byte trailer is optional), file_bytes = key word 2 (must hold 64 + P), pool_base = the DSP view of the pool origin.
 * Mono: PCM at block - bias + 64, both planes the same. Stereo: left at block - bias + 32, right at block - bias + A/2 + 32. Frames = P / (2 * channels).
 * Also sets rate (SP_NATIVE_RATE) and channels. Returns 0, or DKPOOL_E_FORMAT when the numbers do not describe a PCM16 block that lies inside its extent. */
static inline int32_t sp_geometry(uint32_t pool_base, uint32_t block, uint32_t extent,
                                  uint32_t stereo, uint32_t pcm, uint32_t file_bytes,
                                  dkpool_handle *out)
{
    uint32_t chan = stereo ? 2u : 1u, plane, frame_bytes = 2u * chan, l, r;
    if (pcm == 0 || pcm % frame_bytes || file_bytes < 64u || pcm > file_bytes - 64u)
        return DKPOOL_E_FORMAT;
    plane = pcm / chan;
    /* the left plane ends before the right one starts, and the right one ends inside the extent */
    if (extent == 0 || (stereo ? (plane > extent / 2u || extent / 2u + 32u + plane > extent)
                               : (64u + plane > extent)))
        return DKPOOL_E_FORMAT;
    if (block < SP_NATIVE_BLOCK_BIAS || block >= SP_POOL_LIMIT || extent > SP_POOL_LIMIT - block)
        return DKPOOL_E_FORMAT;
    l = pool_base + block - SP_NATIVE_BLOCK_BIAS + (stereo ? 32u : 64u);
    r = stereo ? pool_base + block - SP_NATIVE_BLOCK_BIAS + extent / 2u + 32u : l;
    out->base_l = sp_nw32(l);
    out->base_r = sp_nw32(r);
    out->frames = pcm / frame_bytes;
    out->rate = SP_NATIVE_RATE;
    out->channels = chan;
    return (out->base_l && out->base_r && out->frames) ? 0 : DKPOOL_E_FORMAT;
}

/* The free slot to take: from 0x3ff down to the floor, skipping slots with (slot & 0x7f) == 0 (the loader refuses them), slots this
 * adapter holds (busy[slot] != 0) and slots whose key word 0 is not free (stock uses them). Returns 0 when there is none. */
static inline uint32_t sp_pick_slot(uint32_t floor, const uint32_t *keys, const uint8_t *busy)
{
    uint32_t s;
    if (floor == 0 || floor >= SP_SLOTS)
        return 0;
    for (s = SP_SLOTS - 1u; s >= floor; --s) {
        if ((s & 0x7fu) == 0)
            continue;
        if (!busy[s] && keys[s * SP_KEY_WORDS] == SP_KEY_FREE)
            return s;
    }
    return 0;
}

/* Is a loaded slot gone? A reset or release writes -1 into key word 0. The slot map reads 0 after a reset and must not be used. */
static inline int sp_slot_lost(const uint32_t *keys, uint32_t slot)
{
    return keys[slot * SP_KEY_WORDS] == SP_KEY_FREE;
}

/* Free space in mono PCM16 frames: what is left below the loader's limit after the highest record end. Each record is the block offset
 * (+0x10) plus the extent (+0x14). A little headroom (one extent granule of 8 KiB) stays out; it is not proven that the loader needs
 * none. [open] the exact limit (finding 109 section 2 reads it as 0x19000400 on the offset). */
static inline uint32_t sp_free_frames(const uint32_t *begin, const uint32_t *end)
{
    uint32_t top = 0, headroom = 8192u;
    const uint8_t *p = (const uint8_t *)begin;
    while (p + SP_REC_BYTES <= (const uint8_t *)end) {
        const uint32_t *w = (const uint32_t *)p;
        uint32_t e = w[SP_REC_BLOCK / 4] + w[SP_REC_EXTENT / 4];
        if (e > top)
            top = e;
        p += SP_REC_BYTES;
    }
    if (top + headroom >= SP_POOL_LIMIT)
        return 0;
    return (SP_POOL_LIMIT - top - headroom) / 2u;
}
/* What dkpool_tick reports for a finished load job (`cancelled`: dkpool_cancel flagged it). A job that was cancelled before it started
 * has result DKPOOL_E_LOST already (nothing was loaded). A cancelled job that loaded anyway (it was running) reports DKPOOL_E_LOST too and
 * sets *release: its slot goes back to the stock pool, as no handle will ever name it. Without cancel the result is reported as it is. */
static inline int32_t sp_finish(int32_t result, uint32_t cancelled, uint32_t *release)
{
    *release = 0;
    if (!cancelled)
        return result;
    if (result == 0) {
        *release = 1;
        return DKPOOL_E_LOST;
    }
    return result;
}

/* A slot the project itself loaded (the sample a track's knob D selects, or any stock slot): its planes and frames from the stock tables
 * alone, without the file. keys, map, the record vector [rec_begin, rec_end) and the stereo flags are the loader's tables (finding 109
 * section 1). The PCM length is not in them: the native writer sizes a file as PCM + 0x50 (64-byte header, 16-byte trailer; finding 81
 * "Stereo storage"), and key word 2 is that file size, so P = key[2] - 80, rounded down to whole frames. A file without the trailer
 * then loses at most 8 frames at its end and is never read past it. The token is a nonzero mix of the key and the block offset: it
 * changes when another file takes the slot. Returns 0, DKPOOL_E_NOT_FOUND for no slot (index 0 of a bank, or out of range),
 * DKPOOL_E_LOST for a free or reset slot, DKPOOL_E_FORMAT when the tables do not describe a PCM16 block. */
static inline int32_t sp_describe_stock(uint32_t pool_base, const uint32_t *keys, const int32_t *map,
                                        const uint32_t *rec_begin, const uint32_t *rec_end,
                                        const uint8_t *stereo, uint32_t slot, dkpool_handle *out)
{
    const uint32_t *key, *rec;
    uint32_t count, chan, frame_bytes, file_bytes, pcm;
    int32_t idx, rc;
    if (slot == 0 || slot >= SP_SLOTS || (slot & 0x7fu) == 0)
        return DKPOOL_E_NOT_FOUND;
    key = keys + slot * SP_KEY_WORDS;
    if (key[0] == SP_KEY_FREE)
        return DKPOOL_E_LOST;
    idx = map[slot];
    count = (uint32_t)((const uint8_t *)rec_end - (const uint8_t *)rec_begin) / SP_REC_BYTES;
    if (idx < 0 || (uint32_t)idx >= count)
        return DKPOOL_E_FORMAT;
    rec = (const uint32_t *)((const uint8_t *)rec_begin + (uint32_t)idx * SP_REC_BYTES);
    chan = stereo[slot] ? 2u : 1u;
    frame_bytes = 2u * chan;
    file_bytes = key[2];
    if (file_bytes < 80u + frame_bytes)
        return DKPOOL_E_FORMAT;
    pcm = file_bytes - 80u;
    pcm -= pcm % frame_bytes;
    rc = sp_geometry(pool_base, rec[SP_REC_BLOCK / 4], rec[SP_REC_EXTENT / 4], chan == 2u, pcm,
                     file_bytes, out);
    if (rc != 0)
        return rc;
    out->id = slot;
    out->token = (key[0] ^ key[1] ^ key[2] ^ key[3] ^ rec[SP_REC_BLOCK / 4]) | 1u;
    return 0;
}

#endif
