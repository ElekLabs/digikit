/* generator: the interface of a rhythm generator of digikit/mantra. A generator is a pure function: from its parameters, the pass number and the length of the track it
 * computes the step mask of that pass. It holds no state, knows no track, service or screen, and calls no device function, so the host tests run it as it is. */
#ifndef GENERATOR_H
#define GENERATOR_H
#include <stdint.h>

/* The most steps a track has and the bytes of a mask: bit `s % 8` of byte `s / 8` is step `s`, the layout of dk_sequencer_shape_mask. */
#define GENERATOR_MAX_STEPS 128u
#define GENERATOR_MASK_BYTES 16u

typedef struct generator_params {
    /* Steps that play in a pass; above the track's length it is the length. */
    uint32_t density;
    /* What the generator varies besides density (its own meaning, below `generator.variants`): the offset of spiral, the weight map of gravity. A value out of range is the last one. */
    uint32_t variant;
} generator_params;

/* Writes the mask of pass `pass` for steps 0 to `length` - 1 (`length` is 1 to GENERATOR_MAX_STEPS) into `out`, which the caller has zeroed; `generators_mask` owns the steps at and above `length`. */
typedef void (*generator_mask_fn)(const generator_params *params, uint32_t pass, uint32_t length,
                                  uint8_t out[GENERATOR_MASK_BYTES]);

typedef struct generator {
    const char *name;
    /* How many values `variant` takes: 128 offsets, 3 weight maps. */
    uint32_t variants;
    generator_mask_fn mask;
} generator;

#endif
