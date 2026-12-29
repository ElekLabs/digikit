/* script_vm: the script interpreter, in Rust (script_vm/). Only script_runner's job calls it. */
#ifndef SCRIPT_VM_H
#define SCRIPT_VM_H
#include "generator.h"

/* Starts the run of one pass, and drops a run that did not end.
 * `script` must stay at its address: a new address is verified again.
 * Returns 0, or a negative code. */
int32_t script_vm_start(const uint8_t *script, uint32_t len, const int32_t values[4],
                        const dk_generator_inputs *in);

/* Runs `units` units of the run's budget. Returns DK_JOB_MORE: call again.
 * Returns 0 with the steps in `mask`, or a negative code. */
int32_t script_vm_step(uint32_t units, uint8_t mask[GENERATOR_MASK_BYTES]);

#endif
