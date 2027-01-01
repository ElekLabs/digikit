/* reading.h: what one block of the peer voice plays: a cursor through a region of the sample, at a rate, in a direction, with the fade of a loop. The voice keeps
   the reading of its last block, so that a turn can fade it out under the new one. */
#ifndef SHOT_PEER_READING_H
#define SHOT_PEER_READING_H
#include <dk/peer/loop_fade.h>
#include <dk/peer/loop_in_force.h>
#include <dk/peer/pcm16_reader.h>
#include "voice/shot_voice.h"

/* Field by field: a copy of the whole struct would call memcpy, and a peer voice makes no call. */
static inline __attribute__((always_inline)) void shot_reading_copy(shot_reading *to,
                                                                    const shot_reading *from)
{
    to->cursor.index = from->cursor.index;
    to->cursor.frac = from->cursor.frac;
    to->region.lo = from->region.lo;
    to->region.hi = from->region.hi;
    to->region.loop = from->region.loop;
    to->region.first = from->region.first;
    to->rate = from->rate;
    to->reverse = from->reverse;
    to->fade = from->fade;
}

/* Reads one block of `r` into `out` and moves its cursor. `scratch` holds the second read of a loop's fade. Returns 1 when the sound ended; `*halved` says that
   `out` is at half level (a mix of two reads). */
static inline __attribute__((always_inline)) uint32_t shot_read(const int16_t *pcm, uint32_t frames,
                                                                shot_reading *r, int32_t *out,
                                                                int32_t *scratch, uint32_t *halved)
{
    const dk_pcm16_cursor from = r->cursor;
    const int32_t bottom = r->region.loop ? r->region.first : r->region.lo;
    uint32_t done;
    *halved = dk_loop_fade_reaches(from.index, dk_loop_travel(r->rate), bottom, r->region.hi,
                                   r->fade, r->reverse);
    done = dk_pcm16_read(pcm, frames, &r->cursor, &r->region, r->rate, r->reverse, out);
    if (*halved) {
        dk_loop_fade_read second = dk_loop_fade_second(&from, &r->region, r->fade, r->reverse);
        dk_pcm16_read(pcm, frames, &second.cursor, &second.region, r->rate, r->reverse, scratch);
        dk_loop_fade_mix(out, scratch, from, &r->region, r->rate, r->reverse, r->fade);
    }
    return done;
}

/* Fades `old` out under `out` over the SHOT_FADE_BLOCKS blocks of a turn, `left` of them still to go. Both are at half level (Q30). */
static inline __attribute__((always_inline)) void shot_crossfade(int32_t *out, const int32_t *old,
                                                                 uint32_t left)
{
    int32_t n = (int32_t)((SHOT_FADE_BLOCKS - left) * DK_BLOCK);
    for (uint32_t i = 0; i < DK_BLOCK; ++i) {
        ++n; /* the weight of the new reading, of SHOT_FADE_SAMPLES */
        out[i] = old[i] + ((out[i] >> 7) - (old[i] >> 7)) * n;
    }
}
#endif
