/* script_runner: runs the script of one pass at a time, in a background job. */
#ifndef SCRIPT_RUNNER_H
#define SCRIPT_RUNNER_H
#include "../generator/mantra_script.h"
#include "pass_request.h"

/* No job is free: ask again. */
#define SCRIPT_RUNNER_LATER 1

/* A run's result, in the UI task. `steps` past the track's length are set.
 * A negative `status` is the script's error code: `steps` are not valid.
 * A module unload gives no result. */
typedef void script_result_fn(const pass_request *request, int32_t status,
                              const uint8_t steps[GENERATOR_MASK_BYTES]);

void script_runner_init(script_result_fn *on_result);

/* 1 when no run is on and jobs can run. */
int script_runner_is_idle(void);

/* Loads `script` and starts its run for `request`, of which the job keeps a copy. Call it only when
 * idle. UI task. Returns 0, or SCRIPT_RUNNER_LATER, or the script's negative error code with no
 * run. */
int32_t script_runner_start(const mantra_script *script, const pass_request *request);

#endif
