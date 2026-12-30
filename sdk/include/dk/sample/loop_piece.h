/**
 * @file dk/sample/loop_piece.h
 *
 * The frames of a sample loop and of the fade at its end. A page draws them and a voice plays them from this one rule.
 *
 * A loop with a fade has two pieces of the same length. The piece that goes out is the last part of one pass of the loop. The piece that comes in is beside the loop: it
 * leads into the first frame of the next pass. Forwards it lies before the loop, backwards after it.
 */
#ifndef DK_SAMPLE_LOOP_PIECE_H
#define DK_SAMPLE_LOOP_PIECE_H
/* For maintainers: the implementation is the inline form in <dk/peer/loop_piece.h>, which sdk/src/sample/loop_piece.c exports; a module that calls
   `dk_loop_piece_of` links it. The cases are sdk/tests/sample/loop_piece_cases.txt, and every
   implementation of the rule (a SHARC voice too) is tested against that table. All arithmetic is in 32 bits and rounds down. */
#include <stdint.h>

/** The amount of the longest fade: half of the loop. It is the raw word of a knob at 127. */
#define DK_LOOP_FADE_MAX 0x7f00u

/** What `dk_loop_piece_of` reads. */
typedef struct dk_loop_input {
    uint32_t start;  /**< the first frame of the sample piece that plays */
    uint32_t end;    /**< the frame after its last frame; more than `start`, at most `frames` */
    uint32_t loop;   /**< the frame where the loop begins, as the user set it */
    uint32_t frames; /**< the number of frames of the sample */
    uint32_t least;  /**< the shortest loop, in frames */
    uint32_t
        amount; /**< the length of the fade: 0 for none, `DK_LOOP_FADE_MAX` for half of the loop; more counts as that */
    int reverse; /**< not 0: the loop plays backwards */
} dk_loop_input;

/** A loop and its fade, in frames. */
typedef struct dk_loop_piece {
    uint32_t first;     /**< the first frame of the loop */
    uint32_t end;       /**< the frame after the last frame of the loop */
    uint32_t fade;      /**< the length of each piece of the fade; 0 for no fade */
    uint32_t in_first;  /**< the first frame of the piece that comes in, beside the loop */
    uint32_t out_first; /**< the first frame of the piece that goes out, in the loop */
} dk_loop_piece;

/**
 * Returns the loop and the fade of a sample piece.
 *
 * The loop ends at `end`. It begins at `loop`. It begins at `start` when `loop` is at or before `start`, or at or after `end`. A loop shorter than `least` is made
 * `least` frames long, but never longer than the piece from `start` to `end`. The fade is at most half of the loop, and never longer than the sample beside the loop.
 * @param in the frames and the amount
 * @return the loop and its fade
 */
dk_loop_piece dk_loop_piece_of(const dk_loop_input *in);
#endif
