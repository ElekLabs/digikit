/* pass_inputs: see pass_inputs.h. */
#include "pass_inputs.h"

int pass_inputs_equal(const pass_inputs *a, const pass_inputs *b)
{
    if (a->script_hash != b->script_hash || a->length != b->length)
        return 0;
    for (uint32_t i = 0; i < SCRIPT_PARAMS_MAX; ++i) {
        if (a->values[i] != b->values[i])
            return 0;
    }
    for (uint32_t i = 0; i < GENERATOR_MASK_BYTES; ++i) {
        if (a->trigs[i] != b->trigs[i] || a->previous[i] != b->previous[i])
            return 0;
    }
    return 1;
}
