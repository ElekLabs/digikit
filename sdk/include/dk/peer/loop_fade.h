/**
 * @file dk/peer/loop_fade.h
 *
 * The equal-power fade of a sample loop for a voice of a peer CPU: the second read and the mix, over <dk/peer/pcm16_reader.h>. The frames of the loop and of the fade
 * are those of <dk/sample/loop_piece.h>. The curve is the one of the SHARC reader (sdk/dsp/sample/loop_curve.inc).
 *
 * The fade goes over the last `fade` frames of the loop (in reverse over the first `fade`) into the frames one loop length before (after) them. The second read is the
 * same read with its loop moved by `fade` frames out of the loop: where the first read is in the fade, the second is one loop length away.
 */
#ifndef DK_PEER_LOOP_FADE_H
#define DK_PEER_LOOP_FADE_H
/* For maintainers: a voice that runs on a peer CPU compiles this into itself, like the reader it uses. */
#include <dk/peer/pcm16_reader.h>

/* b of the curve, Q15: 4 (sqrt(1/2) - 1/2) */
#define DK_LOOP_FADE_BEND 27146

/** The second read of a fade: the cursor and the region that give, for each value of the first read, the frame that comes in. */
typedef struct dk_loop_fade_read {
    dk_pcm16_cursor cursor; /**< where the second read starts */
    dk_pcm16_region region; /**< the loop, moved out by the fade */
} dk_loop_fade_read;

/* What the place in a fade is counted with, worked out for one block. A fade can have more frames than a Q16.16 value holds, so whole frames and fraction are
   never one number. A long fade is counted in units of 2^down frames, the smallest unit in which it is below 0xffff of them (1 frame up to 65,534 frames), and the
   fraction of a frame, which is below one step of the curve there, is left out. The place keeps 15 bits of the fade at every length. */
typedef struct dk_loop_fade_scale {
    int32_t edge;  /* the frame where the fade starts */
    uint32_t fade; /* its length in frames */
    uint32_t down; /* log2 of the unit */
    uint32_t per;  /* 2^31 / the fade in units, rounded up to a whole unit */
    uint32_t part; /* what 1/256 of a frame adds, Q31; 0 for a long fade */
} dk_loop_fade_scale;

/* `fade` is not 0. */
static inline __attribute__((always_inline)) dk_loop_fade_scale dk_loop_fade_scale_of(int32_t edge,
                                                                                      uint32_t fade)
{
    uint32_t down = 0, per;
    while (fade >> down >= 0xffffu)
        ++down;
    per = 0x80000000u / (((fade - 1) >> down) + 1);
    return (dk_loop_fade_scale){edge, fade, down, per, down ? 0 : per >> 8};
}

/** How far into the fade the place of a cursor is, Q15 from the edge to the far end of the fade and at most 32767; below 0: not in it. */
static inline __attribute__((always_inline)) int32_t dk_loop_fade_place(const dk_pcm16_cursor *c,
                                                                        const dk_loop_fade_scale *s,
                                                                        uint32_t reverse)
{
    int32_t frames = reverse ? s->edge - c->index : c->index - s->edge;
    uint32_t frac = c->frac;
    if (reverse) { /* the fraction counts down: borrow a frame for it */
        const uint32_t negated = 0u - frac;
        frames += (int32_t)negated >> 16;
        frac = negated & 0xffffu;
    }
    if ((int32_t)((uint32_t)frames | frac) <= 0) /* before the edge, or on it */
        return -1;
    if ((uint32_t)frames >= s->fade)
        return 32767;
    return (int32_t)((((uint32_t)frames >> s->down) * s->per + (frac >> 8) * s->part) >> 16);
}

/**
 * The second read of a block whose first read starts at `at` in `r`, a loop with a fade of `fade` frames: `fade` is at most half of the loop and at most the
 * frames beside it.
 */
static inline __attribute__((always_inline)) dk_loop_fade_read dk_loop_fade_second(
    const dk_pcm16_cursor *at, const dk_pcm16_region *r, uint32_t fade, uint32_t reverse)
{
    const int32_t length = r->hi - r->first, out = reverse ? (int32_t)fade : -(int32_t)fade;
    dk_loop_fade_read second = {*at, {r->lo, r->hi + out, 1, r->first + out}};
    if (reverse) {
        if (at->index >= r->first && at->index < r->first + (int32_t)fade)
            second.cursor.index += length;
    } else {
        if (second.region.first < second.region.lo)
            second.region.lo = second.region.first;
        if (at->index >= r->hi - (int32_t)fade)
            second.cursor.index -= length;
    }
    return second;
}

/**
 * Mixes a block of the two reads into `out`, in Q30: half of the level of the reads, so that a fade cannot clip. Outside the fade a value is the first read's.
 * @param out `DK_BLOCK` values: the first read on entry, the mix on return
 * @param in the second read
 * @param at the cursor before the first read; `r` and `rate` and `reverse` are that read's
 * @param fade the length of the fade in frames, not 0
 */
static inline __attribute__((always_inline)) void
dk_loop_fade_mix(int32_t *out, const int32_t *in, dk_pcm16_cursor at, const dk_pcm16_region *r,
                 uint32_t rate, uint32_t reverse, uint32_t fade)
{
    const dk_loop_fade_scale scale =
        dk_loop_fade_scale_of(reverse ? r->first + (int32_t)fade : r->hi - (int32_t)fade, fade);
    for (uint32_t i = 0; i < DK_BLOCK; ++i) {
        /* a cursor behind a reverse loop (LOOP came up over it) is not in the fade */
        const int32_t t =
            reverse && at.index < r->first ? -1 : dk_loop_fade_place(&at, &scale, reverse);
        if (t < 0) {
            out[i] >>= 1;
        } else {
            int32_t bend, goes, comes;
            bend = (((t * (32767 - t)) >> 15) * DK_LOOP_FADE_BEND) >> 15;
            goes = 32767 - t + bend;
            comes = t + bend;
            out[i] =
                (int16_t)(out[i] >> 16) * (int16_t)goes + (int16_t)(in[i] >> 16) * (int16_t)comes;
        }
        dk_pcm16_step(&at, r, rate, reverse);
    }
}
#endif
