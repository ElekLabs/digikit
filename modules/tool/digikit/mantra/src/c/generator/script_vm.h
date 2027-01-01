/* script_vm: the script interpreter, in Rust (script_vm/). Only passes/script_runner.c calls the
 * run functions. */
#ifndef SCRIPT_VM_H
#define SCRIPT_VM_H
#include "step_mask.h"

/* The limits of a script's declaration (packages/script-lang/decl/isa.toml). */
#define SCRIPT_PARAMS_MAX 4u
#define SCRIPT_TEXT_MAX 24u /* the bytes of a choice */
#define SCRIPT_PARAM_NAME_MAX 18u
#define SCRIPT_CHOICES_MAX 16u
#define SCRIPT_DESCRIPTION_MAX 96u

/* The `max` of a param that ends at the track's length. */
#define SCRIPT_VM_LENGTH_BOUND (-1)

/* The strings are in the script's bytes. */
typedef struct script_vm_param {
    const char *name;
    /* Of a choice: `choice_count` names, one after the other. Else `choice_count` is 0. */
    const char *choices;
    uint32_t choice_count;
    int32_t min, max, default_value;
} script_vm_param;

typedef struct script_vm_description {
    uint32_t param_count;
    uint32_t reads_trigs;
    uint32_t reads_previous;
    const char *description;
    script_vm_param params[SCRIPT_PARAMS_MAX];
} script_vm_description;

/* The inputs of one pass. */
typedef struct script_vm_inputs {
    uint32_t pass;
    /* The steps the track plays before it repeats: 1 to GENERATOR_MAX_STEPS. */
    uint32_t length;
    /* The track number, from 0. */
    uint32_t track;
    /* The trigs of the track that are not muted. All 0 when the script does not read them. */
    const uint8_t *trigs;
    /* The steps of the pass before. All 0 for none. */
    const uint8_t *previous;
} script_vm_inputs;

/* Checks a script file and describes it. Returns 0, or a negative code. Any task. */
int32_t script_vm_describe(const uint8_t *script, uint32_t len, script_vm_description *out);

/* Copies and checks the script, and starts the run of one pass. A run that did not end is
 * dropped. The run keeps no pointer to the arguments. Call it only while no script job runs.
 * Returns 0, or a negative code. */
int32_t script_vm_start(const uint8_t *script, uint32_t len,
                        const int32_t values[SCRIPT_PARAMS_MAX], const script_vm_inputs *in);

/* Runs `units` units of the run's budget. Returns DK_JOB_MORE: call again.
 * Returns 0 with the steps in `mask`, or a negative code. */
int32_t script_vm_step(uint32_t units, uint8_t mask[GENERATOR_MASK_BYTES]);

#endif
