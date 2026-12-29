/**
 * @file dk/platform/io.h
 *
 * An I/O job runs your function in steps on the I/O task, which can wait for the card.
 *
 * Use it to write and delete files. Call `dk_io_post` with a step function and a done function (<dk/runtime/gen/imports.h>).
 * `step(arg)` runs below the UI task. It can block, and it can call `dk_files_create`, `dk_files_write`, `dk_files_close`, `dk_files_abort` and `dk_files_delete`. It returns:
 * - DK_IO_MORE: run it again, after the other jobs.
 * - DK_IO_WAIT: sleep until `dk_io_wake`, which an interrupt handler or any task can call. A wake during the step is kept.
 * - 0: complete.
 * - A negative value: failed.
 *
 * `done(arg, status)` runs one time in the UI task with the last result, or with DK_IO_E_CANCELLED after `dk_io_cancel`. An unloaded module gets no `done`.
 * A write session that is open when the job ends is aborted.
 *
 * While a step waits for a file call, `dk_helper_run` can run a second function. `dk_helper_wait` waits for it:
 *
 *   dk_helper_run(copy_job, &job);      // DK_E_BUSY: call copy_job(&job) here
 *   dk_files_write(files, h, off, buf, len);
 *   dk_helper_wait();
 *
 * The helper function only computes. It calls no import, does not wait and uses at most 4 KiB of stack.
 *
 * Limits: there are at most 8 jobs, and one I/O task for all modules. A step that never returns stops the jobs of all modules. Do a limited amount of work in each step. */
#ifndef DK_IO_H
#define DK_IO_H

/* For maintainers: the I/O task has priority 3; the helper task has priority 3 and a 4 KiB stack. The runtime uses the helper for the read-back hash in dk_files_close; an uncollected module run makes the close hash
   on its own. The values must match runtime/core/src/rs/src/io.rs. */
#include <dk/core/module.h>

#define DK_IO_MORE 1
#define DK_IO_WAIT 2
#define DK_IO_E_CANCELLED (-81)

#endif
