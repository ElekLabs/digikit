/* script_runner: runs the scripts of the waiting passes, one at a time, in a background job. */
#ifndef SCRIPT_RUNNER_H
#define SCRIPT_RUNNER_H
#include "pass_request.h"

/* A run's result, in the UI task. `steps` past the track's length are set.
 * A negative `status` is the script's error code: `steps` are not valid.
 * A module unload gives no result. */
typedef void script_result_fn(const pass_request *request, int32_t status,
                              const uint8_t steps[GENERATOR_MASK_BYTES]);

void script_runner_init(script_result_fn *on_result);

/* Starts the script of the next waiting pass, when none runs. UI task.
 * A run also starts the next one when it ends. */
void script_runner_run_next(void);

#endif
