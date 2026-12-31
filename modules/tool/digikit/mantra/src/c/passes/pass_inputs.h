/* pass_inputs: the values that decide the steps of a pass, besides its pass and track numbers. */
#ifndef PASS_INPUTS_H
#define PASS_INPUTS_H
#include "generator.h"

typedef struct pass_inputs {
    /* `generators_id` of the generator. */
    uint32_t generator;
    int32_t values[GENERATOR_MAX_PARAMS];
    uint32_t length;
    /* The trigs that are not muted. All 0 when the generator does not read trigs. */
    uint8_t trigs[GENERATOR_MASK_BYTES];
} pass_inputs;

/* 1 when both give the same steps. */
int pass_inputs_equal(const pass_inputs *a, const pass_inputs *b);

#endif
