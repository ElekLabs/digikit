/* generators: the list of generators, and runs them. The built-in ones come first, from
 * `dk_generators`, the table patchkit writes; then the saved scripts, by name. */
#ifndef GENERATORS_H
#define GENERATORS_H
#include <stdint.h>

#include "generator.h"

uint32_t generators_count(void);

/* 0 past the end. The reader frees saved scripts in the module's tick: do not keep the pointer
 * after the call, keep `generators_id`. */
const dk_generator_info *generators_at(uint32_t index);

/* 1 when a built-in generator has the name, in any letter case. */
int generators_is_built_in(const char *name);

/* The number of what `g` runs: a saved script's bytes, or a built-in generator's name. */
uint32_t generators_id(const dk_generator_info *g);

/* The generator with this `generators_id`, or 0. */
const dk_generator_info *generators_find_id(uint32_t id);

/* The generator called `name`, or 0 when the list has none. */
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
