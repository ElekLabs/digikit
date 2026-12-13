/* spiral: the golden-ratio generator. Each pass plays `density` steps spread as evenly as a Euclidean rhythm, but the spread slides by the golden ratio from pass to pass, so a pass is a near-copy
 * of the one before with one hit displaced, and the sequence of passes never repeats exactly. `variant` is the offset: the pattern turned by that many steps. */
#ifndef SPIRAL_H
#define SPIRAL_H
#include "generator.h"

#define SPIRAL_VARIANTS 128u

void spiral_mask(const generator_params *params, uint32_t pass, uint32_t length,
                 uint8_t out[GENERATOR_MASK_BYTES]);

#endif
