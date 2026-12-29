/* generators: finds and runs the generators of `dk_generators`, the table patchkit writes. */
#ifndef GENERATORS_H
#define GENERATORS_H
#include <stdint.h>

#include "generator.h"

/* The generator called `name`, or 0 when the table has none. */
const dk_generator_info *generators_find_name(const char *name);

/* The generator whose name has the `name_hash` `hash`, or 0. */
const dk_generator_info *generators_find_hash(uint32_t hash);

uint32_t generators_param_hash(const dk_generator_info *g, uint32_t index);

/* `value` kept in the range of param `index`. A choice goes from 0 to its last index. */
int32_t generators_param_clamp(const dk_generator_info *g, uint32_t index, int32_t value);

/* Runs a C generator. Steps from `length` on are set, so they play as the pattern says.
 * `values` are in declared order. */
void generators_make_steps(const dk_generator_info *g, const int32_t values[GENERATOR_MAX_PARAMS],
                           uint32_t pass, uint32_t length, uint32_t track,
                           uint8_t out[GENERATOR_MASK_BYTES]);

int generators_reads_trigs(const dk_generator_info *g);

/* Sets the steps of `mask` from `length` on. */
void generators_play_past_length(uint32_t length, uint8_t mask[GENERATOR_MASK_BYTES]);

void generators_all_steps(uint8_t out[GENERATOR_MASK_BYTES]);

void generators_copy_mask(uint8_t to[GENERATOR_MASK_BYTES],
                          const uint8_t from[GENERATOR_MASK_BYTES]);

#endif
