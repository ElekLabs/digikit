/* generator: what every rhythm generator of digikit/mantra shares. A generator is a folder `generators/<name>/` with a `generator.toml` (name, label, description and up to four
 * parameters) and a `generate.c` that holds the one function
 *
 *     void generate(const <name>_params *p, const dk_generator_inputs *in, uint8_t mask[16]);
 *
 * `<name>_params` and the names of the choices come from the declaration (patchkit writes `<name>_params.h`). The function is pure: no SDK call, no global, no allocation. It writes
 * the steps 0 to `in->length` - 1 of the mask of pass `in->pass` into `mask`, which the caller has zeroed; the steps from `in->length` are the owner's (`generators_mask`).
 * patchkit also writes one wrapper per generator and the table `dk_generators` (name, label, description, parameters and the wrapper, which takes the values as a plain array,
 * clamps each to its declared range and fills the typed struct). The inputs are passed by pointer, so the struct can grow. */
#ifndef GENERATOR_H
#define GENERATOR_H
#include <stdint.h>

#include "generator_limits.h"

/* The most steps a track has and the bytes of a mask: bit `s % 8` of byte `s / 8` is step `s`, the layout of dk_sequencer_shape_mask. */
#define GENERATOR_MAX_STEPS 128u
#define GENERATOR_MASK_BYTES 16u
/* The limits of a `generator.toml` (GENERATOR_MAX_NAME, _LABEL, _DESCRIPTION, _CHOICES, and GENERATOR_MAX_PARAMS, the length of `values` of a generator call) are in `generator_limits.h`, which patchkit writes from
 * its own limits: it refuses a declaration beyond them. */

typedef struct dk_generator_inputs {
    /* The pass the mask is for. */
    uint32_t pass;
    /* The steps the track plays before it wraps: 1 to GENERATOR_MAX_STEPS. */
    uint32_t length;
    /* The 0-based track the mask is for. */
    uint32_t track;
} dk_generator_inputs;

/* A generator as the table calls it: `values` holds the value of each declared parameter in order (an index for a choice), as many as it declares, of at most four. */
typedef void dk_generator_fn(const int32_t values[4], const dk_generator_inputs *in,
                             uint8_t mask[16]);

/* DK_GENERATOR_LENGTH_VALUE is a number whose largest value is the length of the track the generator plays on (`generator.toml`: `max = "length"`): its wrapper holds it to `in->length`, and the declared `max` is the longest
 * track, GENERATOR_MAX_STEPS, which is what a stored value is held to. */
enum { DK_GENERATOR_VALUE = 0, DK_GENERATOR_CHOICE = 1, DK_GENERATOR_LENGTH_VALUE = 2 };

/* One declared parameter: a number from `min` to `max` (a DK_GENERATOR_LENGTH_VALUE: to the track's length), or a choice among `choice_count` labels (its values are 0 to `choice_count` - 1). */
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

typedef struct dk_generator_info {
    const char *name;
    const char *label;
    const char *description;
    uint32_t param_count;
    const dk_generator_param *params;
    dk_generator_fn *run;
} dk_generator_info;

/* The generators of the module, in the order of their folder names (written by patchkit). */
extern const dk_generator_info dk_generators[];
extern const uint32_t dk_generators_count;

/* `v` held to `min` to `max`: what the wrappers do with each value. */
static inline int32_t dk_generator_clamp(int32_t v, int32_t min, int32_t max)
{
    return v < min ? min : (v > max ? max : v);
}

#endif
