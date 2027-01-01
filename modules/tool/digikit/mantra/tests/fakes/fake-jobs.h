/* A fake job queue (dk_job_post) and a fake script run.
 * A job waits until the test calls `run_job`, so the test can change things during a run.
 * The fake script plays the first `values[0]` trigs of steps 0 to 7, or the first `values[0]`
 * steps when no trig is given. Steps 8 to 15 are the bits of the pass number. It takes a few job
 * steps. A driver can set `fake_steps` in its place.
 * `script_tracks` records the track of each run. Include it once in a driver. */
#ifndef FAKE_JOBS_H
#define FAKE_JOBS_H
#include <assert.h>
#include <string.h>

#include <dk/platform/job.h>

#include "generator/script_vm.h"

/* The answer to a post: 0 accepts the job, else a negative error. */
int32_t post_result;
/* 1: the job ends with no task to run it. */
int no_executor;
/* 1: the job ends cancelled, as at a module unload. */
int cancelled;
uint32_t posts;
static dk_job_step_fn *job_step;
static dk_job_done_fn *job_done;
static void *job_arg;
/* The answer to a load: 0, or the code of a script that does not load. */
int32_t script_load_result;
int32_t script_result;
uint32_t script_runs;
uint32_t script_tracks[64];
void (*fake_steps)(const uint8_t *script, const script_vm_inputs *in,
                   uint8_t mask[GENERATOR_MASK_BYTES]);
static uint8_t script_steps[GENERATOR_MASK_BYTES];
static uint32_t job_steps_left;
static uint32_t started_track;

int32_t dk_job_post(dk_job_step_fn *step, dk_job_done_fn *done, void *arg)
{
    assert(!job_step && "one script job at a time");
    if (post_result)
        return post_result;
    job_step = step;
    job_done = done;
    job_arg = arg;
    return (int32_t)++posts;
}

/* Runs the waiting job to its end and calls its done function. */
void run_job(void)
{
    if (!job_step)
        return;
    int32_t status = cancelled ? DK_JOB_E_CANCELLED : DK_E_NO_EXECUTOR;
    if (!cancelled && !no_executor) {
        do
            status = job_step(job_arg);
        while (status == DK_JOB_MORE);
    }
    job_step = 0;
    job_done(job_arg, status);
}

void fake_jobs_reset(void)
{
    post_result = 0;
    no_executor = 0;
    cancelled = 0;
    job_step = 0;
    script_load_result = 0;
    script_result = 0;
    script_runs = 0;
    posts = 0;
}

#ifndef FAKE_JOBS_REAL_VM
int32_t script_vm_start(const uint8_t *script, uint32_t len, const int32_t values[4],
                        const script_vm_inputs *in)
{
    assert(script && len);
    assert(!job_step && "no job uses the interpreter");
    if (script_load_result)
        return script_load_result;
    started_track = in->track;
    memset(script_steps, 0, sizeof script_steps);
    job_steps_left = 3;
    if (fake_steps) {
        fake_steps(script, in, script_steps);
        return 0;
    }
    uint32_t has_trigs = 0;
    for (uint32_t b = 0; b < GENERATOR_MASK_BYTES; ++b)
        has_trigs |= in->trigs[b];
    int32_t left = values[0];
    for (uint32_t s = 0; s < 8u && left > 0; ++s) {
        if (!has_trigs || (in->trigs[0] >> s & 1u)) {
            script_steps[0] = (uint8_t)(script_steps[0] | (1u << s));
            --left;
        }
    }
    script_steps[1] = (uint8_t)in->pass;
    return 0;
}

int32_t script_vm_step(uint32_t units, uint8_t mask[GENERATOR_MASK_BYTES])
{
    assert(units);
    if (job_steps_left == 3) /* a run counts from its first step */
        script_tracks[script_runs++ % 64u] = started_track;
    if (--job_steps_left)
        return DK_JOB_MORE;
    if (script_result)
        return script_result;
    memcpy(mask, script_steps, GENERATOR_MASK_BYTES);
    return 0;
}

#endif /* FAKE_JOBS_REAL_VM */

#endif
