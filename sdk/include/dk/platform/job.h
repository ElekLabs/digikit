/**
 * @file dk/platform/job.h
 *
 * A background job runs your function in steps on a background task.
 *
 * Use it for work that is too long for the UI task. Call `dk_job_post` with a step function and a done function (<dk/runtime/gen/imports.h>).
 * `step(arg)` returns DK_JOB_MORE (run it again), 0 (complete) or a negative error. It computes on your own memory and calls no import.
 * `done(arg, status)` runs one time in the UI task with the last result, or with DK_JOB_E_CANCELLED after `dk_job_cancel`. When no task can run the job, `status` is DK_E_NO_EXECUTOR.
 *
 * Limits: the background task also does other work, so one step must take much less than 10 ms. Split a long job into many steps. */
#ifndef DK_JOB_H
#define DK_JOB_H

/* For maintainers: the task is the firmware's loader worker where the port declares it (DT2, DN2), else the runtime's I/O task (Syntakt). It is shared with the stock sample loads or the project store's jobs.
   The values must match runtime/core/src/rs/src/worker.rs. */
#include <dk/core/module.h>

#define DK_JOB_MORE 1
#define DK_JOB_E_CANCELLED (-80)

#endif
