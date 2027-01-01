/* step_mask: the bit field of the steps that play.
 * Bit `s % 8` of byte `s / 8` is step `s`, as in dk_sequencer_shape_mask. */
#ifndef STEP_MASK_H
#define STEP_MASK_H
#include <stdint.h>

/* The most steps of a track, and the bytes of the bit field. */
#define GENERATOR_MAX_STEPS 128u
#define GENERATOR_MASK_BYTES 16u

/* Sets the steps of `mask` from `length` on, so they play as the pattern says. */
void step_mask_play_past_length(uint32_t length, uint8_t mask[GENERATOR_MASK_BYTES]);

void step_mask_all(uint8_t out[GENERATOR_MASK_BYTES]);

void step_mask_copy(uint8_t to[GENERATOR_MASK_BYTES], const uint8_t from[GENERATOR_MASK_BYTES]);

#endif
