/* gravity: the beat-weight generator. Every step of a bar has a fixed weight from its place in the bar, and `density` picks the heaviest steps: raising it adds steps in the order of weight, so each
 * density is a groove. `variant` is the weight map: four-on-the-floor, offbeat-led or broken. The pass does not change the pattern. Steps are 16ths and a bar is 16 steps; a longer track repeats
 * the bar, and a heavier place of every bar comes before a lighter one of any. */
#ifndef GRAVITY_H
#define GRAVITY_H
#include "generator.h"

enum { GRAVITY_FLOOR = 0, GRAVITY_OFFBEAT = 1, GRAVITY_BROKEN = 2, GRAVITY_MAPS };

/* The places of a bar (0 to 15) heaviest first for map `map`: the order `gravity_mask` adds steps in. A map outside the table is the last one. */
const uint8_t *gravity_order(uint32_t map);

void gravity_mask(const generator_params *params, uint32_t pass, uint32_t length,
                  uint8_t out[GENERATOR_MASK_BYTES]);

#endif
