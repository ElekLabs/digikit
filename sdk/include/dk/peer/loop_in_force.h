/**
 * @file dk/peer/loop_in_force.h
 *
 * Which loop and fade a voice of a peer CPU plays in a block, when the user or a modulation changes them under a note. The frames that are asked for are those of
 * <dk/sample/loop_piece.h>. The voice keeps what is in force in its state.
 *
 * A new first frame or end holds at once. A new length of the fade over the same loop holds from the next pass: it is taken in a block that sounds neither the old
 * nor the new fade, so that no weight jumps under a sounding frame. It is taken at once where a block covers the whole loop, and where the sample does not have the
 * frames that the old length reads in this direction (a change of direction).
 */
#ifndef DK_PEER_LOOP_IN_FORCE_H
#define DK_PEER_LOOP_IN_FORCE_H
/* For maintainers: the same rule for a SHARC voice is _dk_loop_fade_take (sdk/dsp/sample/loop_fade.inc). Both are tested against
   sdk/tests/sample/loop_in_force_cases.txt. */
#include <dk/sample/loop_piece.h>
#include <stdint.h>

/** The loop and the fade that a note plays, in frames. All 0 before the first block of a note. */
typedef struct dk_loop_in_force {
    uint32_t first; /**< the first frame of the loop */
    uint32_t end;   /**< the frame after its last frame */
    uint32_t fade;  /**< the length of the fade; 0 for none */
} dk_loop_in_force;

/** The frames that a block can move over at `rate` (frames for each value, Q16.16), rounded up. */
static inline __attribute__((always_inline)) int32_t dk_loop_travel(uint32_t rate)
{
    return (int32_t)(rate >> 11) + 1;
}

/** Tells whether a block from the frame `index`, `travel` frames long, can sound a fade of `fade` frames of the loop `first` to `end - 1`. */
static inline __attribute__((always_inline)) int dk_loop_fade_reaches(int32_t index, int32_t travel,
                                                                      int32_t first, int32_t end,
                                                                      uint32_t fade,
                                                                      uint32_t reverse)
{
    if (!fade)
        return 0;
    if (reverse)
        return index - travel - 1 < first + (int32_t)fade;
    return index + travel + 1 >= end - (int32_t)fade;
}

/**
 * Takes what is asked for into what is in force, as far as this block can, and returns the length of the fade to play.
 * @param now the loop and the fade in force
 * @param asked the loop and the fade that are asked for, made for the direction `reverse`
 * @param frames the number of frames of the sample
 * @param index the frame of the cursor
 * @param rate the frames to move for each value, Q16.16
 * @param reverse 1: the loop plays backwards
 */
static inline __attribute__((always_inline)) uint32_t
dk_loop_in_force_take(dk_loop_in_force *now, const dk_loop_piece *asked, uint32_t frames,
                      int32_t index, uint32_t rate, uint32_t reverse)
{
    const int32_t travel = dk_loop_travel(rate);
    const uint32_t longer = asked->fade > now->fade ? asked->fade : now->fade;
    const uint32_t beside = reverse ? frames - asked->end : asked->first;
    if (now->first != asked->first || now->end != asked->end || now->fade > beside ||
        travel + 8 >= (int32_t)(asked->end - asked->first) ||
        !dk_loop_fade_reaches(index, travel, (int32_t)asked->first, (int32_t)asked->end, longer,
                              reverse)) {
        now->first = asked->first;
        now->end = asked->end;
        now->fade = asked->fade;
    }
    return now->fade;
}
#endif
