/* Background jobs: dk_job_post(step, done, arg) and dk_job_cancel(id) run work on a background task: the firmware's loader worker where the port declares it (DT2, DN2), the runtime's I/O task otherwise (Syntakt). The contract is the same on both; a job that finds no task ends with E_NO_EXECUTOR.
 *
 * step(arg) returns DK_JOB_MORE to be called again, 0 when finished, or a negative error. done(arg, status) is called once
 * in the UI task with the last result, or DK_JOB_E_CANCELLED after a cancel. A step runs in the background task: it computes on
 * its own memory and calls no import. The task is shared (with the stock sample loads, or with the project store's jobs), so a step should take
 * well under 10 ms; a long job is many steps.
 *
 * The values must match runtime/core/src/rs/src/worker.rs. */
#ifndef DK_JOB_H
#define DK_JOB_H

#include <dk/core/module.h>

#define DK_JOB_MORE 1
#define DK_JOB_E_CANCELLED (-80)

#endif
