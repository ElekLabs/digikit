/* generator: the types that all generators of mantra use.
 * A generator is a folder `generators/<name>/` with `generator.toml` and `generate.c`:
 *
 *     void generate(const <name>_params *p, const dk_generator_inputs *in, uint8_t mask[16]);
 *
 * Patchkit writes `<name>_params.h` from the declaration, a wrapper and the table
 * `dk_generators`.
 * The wrapper keeps each value in its range and fills the params struct.
 * The function makes no SDK call, uses no global and allocates nothing.
 * It writes steps 0 to `in->length` - 1 of pass `in->pass` to `mask`. `mask` starts as zeros.
 * `generators_make_steps` sets the steps from `in->length` on.
 * Inputs come by pointer, so the struct can grow.
 *
 * A folder with `generate.gen` holds a script (packages/script-lang) in place of `generate.c`.
 * The table has its bytes, and the script declares its params. */
#ifndef GENERATOR_H
#define GENERATOR_H
#include <stdint.h>

#include "generator_limits.h"

/* The most steps of a track, and the bytes of the step bit field.
 * Bit `s % 8` of byte `s / 8` is step `s`, as in dk_sequencer_shape_mask. */
#define GENERATOR_MAX_STEPS 128u
#define GENERATOR_MASK_BYTES 16u
/* `generator_limits.h` has the limits of `generator.toml` (GENERATOR_MAX_NAME and others).
 * Patchkit writes it and refuses a declaration over a limit. */

typedef struct dk_generator_inputs {
    /* The pass number. */
    uint32_t pass;
    /* The steps the track plays before it repeats: 1 to GENERATOR_MAX_STEPS. */
    uint32_t length;
    /* The track number, from 0. */
    uint32_t track;
    /* The trigs of the track that are not muted. 0 when the generator does not read them. */
    const uint8_t *trigs;
} dk_generator_inputs;

/* A C generator as the table calls it.
 * `values` has the declared params in order, at most four. A choice is an index. */
typedef void dk_generator_fn(const int32_t values[4], const dk_generator_inputs *in,
                             uint8_t mask[16]);

/* DK_GENERATOR_LENGTH_VALUE is a number that ends at the track's length (`max = "length"`).
 * The wrapper keeps it at `in->length`. Its `max` is GENERATOR_MAX_STEPS, the limit of stored
 * values. */
enum { DK_GENERATOR_VALUE = 0, DK_GENERATOR_CHOICE = 1, DK_GENERATOR_LENGTH_VALUE = 2 };

/* One declared param: a number from `min` to `max`, or one of `choice_count` choices. */
typedef struct dk_generator_param {
    const char *name;
    const char *label;
    uint32_t kind;
    int32_t min;
    int32_t max;
    int32_t default_value;
    uint32_t choice_count;
    const char *const *choices;
} dk_generator_param;

/* A compiled script, and whether it reads the trigs. */
typedef struct dk_generator_script {
    const uint8_t *bytes;
    uint32_t len;
    uint32_t reads_trigs;
} dk_generator_script;

/* One generator. It has `run` (C) or `script`; the other is 0. */
typedef struct dk_generator_info {
    const char *name;
    const char *label;
    const char *description;
    uint32_t param_count;
    const dk_generator_param *params;
    dk_generator_fn *run;
    const dk_generator_script *script;
} dk_generator_info;

/* All generators, in folder name order. Patchkit writes the table. */
extern const dk_generator_info dk_generators[];
extern const uint32_t dk_generators_count;

/* `v` kept from `min` to `max`. The wrappers use it. */
static inline int32_t dk_generator_clamp(int32_t v, int32_t min, int32_t max)
{
    return v < min ? min : (v > max ? max : v);
}

#endif
