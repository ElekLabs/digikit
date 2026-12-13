/* generators: the table of the generators of digikit/mantra. A new generator is a file and a row of this table; the choice `generator` of workbench.toml lists the same rows in the same order
 * (mantra.c checks the count at compile time). */
#ifndef GENERATORS_H
#define GENERATORS_H
#include <stdint.h>

#include "generator.h"

/* The ids, the index in the table and the value of the settings' choice. */
enum { GENERATOR_SPIRAL = 0, GENERATOR_GRAVITY = 1, GENERATORS_COUNT };

/* The generator of `id`, or 0 for an id outside the table. */
const generator *generators_find(uint32_t id);

/* Writes the mask of pass `pass` of a track of `length` steps to all GENERATOR_MASK_BYTES of `out`: the generator's steps 0 to `length` - 1 (`length` is clamped to GENERATOR_MAX_STEPS), and every step from `length` set (it plays as the pattern says). A `length` of 0 sets all steps: no step is covered. */
void generators_mask(const generator *g, const generator_params *params, uint32_t pass,
                     uint32_t length, uint8_t out[GENERATOR_MASK_BYTES]);

/* The generators in the table. */
uint32_t generators_count(void);

#endif
