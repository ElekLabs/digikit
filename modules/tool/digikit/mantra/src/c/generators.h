/* generators: mantra's use of its generators (generators/, written into the table `dk_generators` by patchkit). It owns the choice of the settings, which names a generator by its place in
 * the `generator` choice of workbench.toml, and the steps of a mask past the track's length. The choice index stays what it is whatever the order of the folders. */
#ifndef GENERATORS_H
#define GENERATORS_H
#include <stdint.h>

#include "generator.h"

/* The values of the choice `generator` of workbench.toml, in its order; the stored value of a lane means the same generator for good. */
enum { GENERATOR_SPIRAL = 0, GENERATOR_GRAVITY = 1, GENERATORS_COUNT };

/* The generator of the choice `id`, found by its name in the table, or 0 for an id outside the choice. */
const dk_generator_info *generators_find(uint32_t id);

/* Writes the mask of pass `pass` of track `track`, of `length` steps, to all GENERATOR_MASK_BYTES of `out`: the generator's steps 0 to `length` - 1 (`length` is clamped to GENERATOR_MAX_STEPS; `values` are its
 * parameters in the order it declares), and every step from `length` set (it plays as the pattern says). A `length` of 0 sets all steps: no step is covered. */
void generators_mask(const dk_generator_info *g, const int32_t values[4], uint32_t pass,
                     uint32_t length, uint32_t track, uint8_t out[GENERATOR_MASK_BYTES]);

#endif
