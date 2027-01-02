/**
 * @file dk/peer/pcm16_reader.h
 *
 * Reads blocks of a mono 16-bit sample at any rate, forward or in reverse, with linear interpolation.
 *
 * The position of a voice is a cursor. A region gives the frames that the cursor can use, and tells whether it is a loop. One call reads one block of `DK_BLOCK`
 * values. The output is Q31: a sample of 32767 is 32767 * 65536. Use it for a voice that runs on a ColdFire; a voice for a SHARC DSP uses the SDK sample kernels.
 *
 * A read never leaves the sample, whatever the region says: a frame before the first or after the last is read as that frame.
 */
#ifndef DK_PEER_PCM16_READER_H
#define DK_PEER_PCM16_READER_H
/* For maintainers: the headers of dk/peer are code that the voice of a peer CPU compiles into itself. Such a voice has no imports and makes no call, so its code is inline here
   and not in the system package (the rule `no-fat-inline` is for the UI and sample view headers). */
#include <dk/machines/gen/machine.h> /* DK_BLOCK */
#include <stdint.h>

/** The position in the sample. */
typedef struct dk_pcm16_cursor {
    int32_t index; /**< the frame */
    uint32_t frac; /**< the fraction of a frame, 0 to 65535 */
} dk_pcm16_cursor;

/** The frames that a block can use: `lo` to `hi - 1`. */
typedef struct dk_pcm16_region {
    int32_t lo; /**< the first frame */
    int32_t hi; /**< the frame after the last one */
    uint32_t
        loop; /**< 1: the cursor goes back into the loop when it leaves the region, once in a step */
    int32_t
        first; /**< the first frame of the loop `first` to `hi - 1`, at least `lo`. Forward, the frames from `lo` to it sound once, before the first pass; in
                        reverse the cursor goes back when it passes it. `lo` for a loop from the start */
} dk_pcm16_region;

/** The value between two frames: `a` at `frac` 0, `b` at `frac` 65536. */
static inline __attribute__((always_inline)) int32_t dk_pcm16_lerp(int32_t a, int32_t b,
                                                                   uint32_t frac)
{
    return (int32_t)(((uint32_t)a << 16) + (uint32_t)(b - a) * frac);
}

/* The lowest frame a cursor can move to: in reverse a loop goes back at its first frame. */
static inline __attribute__((always_inline)) int32_t dk_pcm16_bottom(const dk_pcm16_region *r,
                                                                     uint32_t reverse)
{
    return r->loop && reverse ? r->first : r->lo;
}

/* No frame of the block can be at or past an edge of the region: the loop without a test for each frame. */
static inline __attribute__((always_inline)) int
dk_pcm16_inside(const dk_pcm16_cursor *c, const dk_pcm16_region *r, uint32_t rate, uint32_t reverse)
{
    uint32_t travel = rate * DK_BLOCK; /* Q16.16 frames */
    if (reverse)                       /* the next frame of the first value must be inside too */
        return c->index < r->hi - 1 &&
               c->index - (int32_t)((travel - c->frac + 0xffffu) >> 16) >= dk_pcm16_bottom(r, 1);
    return c->index >= r->lo && c->index + (int32_t)((c->frac + travel) >> 16) < r->hi - 1;
}

/* The frame that is read for `index` in a sample of `frames` frames: the nearest one inside it. */
static inline __attribute__((always_inline)) int32_t dk_pcm16_frame(int32_t index, int32_t frames)
{
    if ((uint32_t)index < (uint32_t)frames) /* one test for both ends */
        return index;
    return index < 0 ? 0 : frames - 1;
}

/**
 * Moves a cursor one value on, forward or in reverse, and in a loop back into it when it left the region. The one rule of `dk_pcm16_read`: code that follows the
 * places of a read (a mix that weighs them) moves its own cursor with this.
 * @return 1 when the cursor left the region: the sound ended
 */
static inline __attribute__((always_inline)) uint32_t dk_pcm16_step(dk_pcm16_cursor *c,
                                                                    const dk_pcm16_region *r,
                                                                    uint32_t rate, uint32_t reverse)
{
    int32_t idx = c->index, bottom = dk_pcm16_bottom(r, reverse);
    uint32_t frac = c->frac, out;
    if (reverse) {
        idx -= (int32_t)(rate >> 16);
        if (frac < (rate & 0xffff)) {
            --idx;
            frac += 65536u;
        }
        frac -= rate & 0xffff;
    } else {
        frac += rate & 0xffff;
        idx += (int32_t)(rate >> 16) + (int32_t)(frac >> 16);
        frac &= 0xffff;
    }
    out = idx < bottom || idx >= r->hi;
    if (out && r->loop && r->hi - r->first >= 2) {
        idx += idx >= r->hi ? r->first - r->hi
                            : r->hi - r->first; /* by the length of the loop, once */
        out = idx < bottom || idx >= r->hi;
    }
    c->index = idx;
    c->frac = frac;
    return out;
}

/**
 * Reads one block and moves the cursor.
 * @param pcm the frames of the sample
 * @param frames the number of frames at `pcm`; 0: a silent block, and the sound ended
 * @param c the cursor, inside the region
 * @param r the region
 * @param rate the frames to move for each value, Q16.16, at most 64 << 16
 * @param reverse 1: move to lower frames
 * @param out `DK_BLOCK` values; after the last frame of a region that is not a loop they are 0
 * @return 1 when the cursor left the region: the sound ended in this block
 */
static inline __attribute__((always_inline)) uint32_t
dk_pcm16_read(const int16_t *pcm, uint32_t frames, dk_pcm16_cursor *c, const dk_pcm16_region *r,
              uint32_t rate, uint32_t reverse, int32_t *out)
{
    int32_t idx = c->index, lo = r->lo, hi = r->hi;
    const int32_t size = (int32_t)frames;
    uint32_t frac = c->frac, done = !size, i = 0;
    /* the loop without a test for each frame needs a region inside the sample */
    if (lo >= 0 && hi <= size && dk_pcm16_inside(c, r, rate, reverse)) {
        /* one Q16.16 offset from the first frame for both directions: a block moves at most 2^27 */
        const int16_t *p = pcm + idx;
        int32_t at = (int32_t)frac, step = reverse ? -(int32_t)rate : (int32_t)rate;
        for (; i < DK_BLOCK; ++i) {
            const int16_t *f = p + (at >> 16);
            out[i] = dk_pcm16_lerp(f[0], f[1], (uint16_t)at);
            at += step;
        }
        c->index = idx + (at >> 16);
        c->frac = (uint16_t)at;
        return 0;
    }
    while (i < DK_BLOCK && !done) {
        int32_t next;
        if (idx < lo || idx >= hi) {
            done = 1;
            break;
        }
        next = idx + 1;
        if (r->loop && !reverse && next >= hi)
            next = r->first;
        else if (next > hi - 1)
            next = hi - 1;
        out[i++] =
            dk_pcm16_lerp(pcm[dk_pcm16_frame(idx, size)], pcm[dk_pcm16_frame(next, size)], frac);
        {
            dk_pcm16_cursor at = {idx, frac};
            done = dk_pcm16_step(&at, r, rate, reverse);
            idx = at.index;
            frac = at.frac;
        }
    }
    for (; i < DK_BLOCK; ++i)
        out[i] = 0;
    c->index = idx;
    c->frac = frac;
    return done;
}
#endif
