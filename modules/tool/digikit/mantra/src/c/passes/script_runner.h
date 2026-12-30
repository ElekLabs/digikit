/* script_runner: runs the script of one pass at a time in a background job. */
#ifndef SCRIPT_RUNNER_H
#define SCRIPT_RUNNER_H
#include <dk/core/module.h>

#include "pass_request.h"

/* A run's result, in the UI task. `steps` past the track's length are set.
 * A negative `status` is the script's error code: `steps` are not valid.
 * A module unload gives no result. */
typedef void script_result_fn(const pass_request *request, int32_t status,
                              const uint8_t steps[GENERATOR_MASK_BYTES]);

void script_runner_init(script_result_fn *on_result);

/* 0 while a script runs, and after the firmware had no task for a job. */
int script_runner_is_idle(void);

/* Copies `request`, whose generator is a script, and runs it. UI task, when idle.
 * Returns 0, or a negative error and nothing runs (DK_E_BUSY: try later). */
int32_t script_runner_start(const pass_request *request);

#endif
