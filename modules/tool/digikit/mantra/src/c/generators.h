/* generators: mantra's use of its generators (generators/, written into the table `dk_generators` by patchkit).
 * Generators and parameters are found by name, never by their place in the table. */
#ifndef GENERATORS_H
#define GENERATORS_H
#include <stdint.h>

#include "generator.h"

/* The generator called `name`, or 0 when the table has none. */
const dk_generator_info *generators_find_name(const char *name);

/* The generator whose name has the hash `hash` (`name_hash`), or 0. */
const dk_generator_info *generators_find_hash(uint32_t hash);

/* The hash of the name of parameter `index` of `g`. */
uint32_t generators_param_hash(const dk_generator_info *g, uint32_t index);

/* `value` held to the declared range of parameter `index` of `g` (a choice to 0 to its last). */
int32_t generators_param_clamp(const dk_generator_info *g, uint32_t index, int32_t value);

/* Writes the mask of pass `pass` of track `track` to all GENERATOR_MASK_BYTES of `out`: the generator's steps
 * below `length` (clamped to GENERATOR_MAX_STEPS), and every step from `length` on set, so it plays as the
 * pattern says. `values` are the generator's parameters in the order it declares them. A `length` of 0 sets
 * all steps. */
void generators_mask(const dk_generator_info *g, const int32_t values[GENERATOR_MAX_PARAMS],
                     uint32_t pass, uint32_t length, uint32_t track,
                     uint8_t out[GENERATOR_MASK_BYTES]);

/* The mask that lets every step play. */
void generators_all_steps(uint8_t out[GENERATOR_MASK_BYTES]);

/* Copies a mask. */
void generators_copy_mask(uint8_t to[GENERATOR_MASK_BYTES],
                          const uint8_t from[GENERATOR_MASK_BYTES]);

#endif
