/* script_vm: the script interpreter, in Rust (script_vm/). Only passes/script_runner.c calls the
 * run functions. */
#ifndef SCRIPT_VM_H
#define SCRIPT_VM_H
#include "generator.h"

/* The `max` of a param that ends at the track's length. */
#define SCRIPT_VM_LENGTH_BOUND (-1)

typedef struct script_vm_param {
    const uint8_t *name; /* in the script's bytes, not ended by NUL */
    uint32_t name_len;   /* at most 24 */
    int32_t min, max, default_value;
} script_vm_param;

typedef struct script_vm_description {
    uint32_t param_count;
    uint32_t reads_trigs;
    uint32_t reads_previous;
    script_vm_param params[GENERATOR_MAX_PARAMS];
} script_vm_description;

/* Checks a script file and describes it. Returns 0, or a negative code. Any task. */
int32_t script_vm_describe(const uint8_t *script, uint32_t len, script_vm_description *out);

/* Copies and checks the script, and starts the run of one pass. A run that did not end is
 * dropped. The run keeps no pointer to the arguments. Call it only while no script job runs.
 * Returns 0, or a negative code. */
int32_t script_vm_start(const uint8_t *script, uint32_t len, const int32_t values[4],
                        const dk_generator_inputs *in);

/* Runs `units` units of the run's budget. Returns DK_JOB_MORE: call again.
 * Returns 0 with the steps in `mask`, or a negative code. */
int32_t script_vm_step(uint32_t units, uint8_t mask[GENERATOR_MASK_BYTES]);

#endif
