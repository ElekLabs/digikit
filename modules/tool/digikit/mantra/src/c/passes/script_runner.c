/* script_runner: see script_runner.h. */
#include "script_runner.h"

#include <dk/core/log.h>
#include <dk/platform/job.h>

#include "../generator/script_store.h"
#include "../generator/script_vm.h"
#include "pass_queue.h"

/* `start` found no job for the run. */
#define LATER 1

/* The budget units of one job step. 16 units take about 2 ms at most (finding 250), and a step
 * must take much less than 10 ms. */
#define UNITS_PER_STEP 16u

/* The job's task writes `steps` while a job runs, else the UI task writes both. */
static struct {
    pass_request request;
    uint8_t steps[GENERATOR_MASK_BYTES];
} job;
static script_result_fn *result_fn;
static int is_running;
static int no_executor;

void script_runner_init(script_result_fn *on_result)
{
    result_fn = on_result;
    is_running = 0;
    no_executor = 0;
}

static int32_t run_step(void *arg)
{
    (void)arg;
    const int32_t r = script_vm_step(UNITS_PER_STEP, job.steps);
    if (r == 0)
        step_mask_play_past_length(job.request.inputs.length, job.steps);
    return r;
}

static void finish(void *arg, int32_t status)
{
    (void)arg;
    is_running = 0;
    if (status == DK_E_NO_EXECUTOR) {
        no_executor = 1;
        dk_log(DK_LOG_WARN, "mantra scripts cannot run", (uint32_t)status);
        return;
    }
    if (status == DK_JOB_E_CANCELLED)
        return;
    const pass_request done = job.request; /* `result_fn` can start a run. */
    result_fn(&done, status, job.steps);
    script_runner_run_next();
}

/* Loads `script` and runs it for `request`. The job keeps a copy of `request`.
 * Returns 0, or LATER, or the script's negative error code; only 0 runs a job. */
static int32_t start(const mantra_script *script, const pass_request *request)
{
    const pass_inputs *inputs = &request->inputs;
    const script_vm_inputs in = {request->pass, inputs->length, request->track, inputs->trigs,
                                 inputs->previous};
    const int32_t r = script_vm_start(script->bytes, script->len, inputs->values, &in);
    if (r != 0)
        return r;
    job.request = *request;
    /* After the post, this task must not write `job`. */
    is_running = 1;
    if (dk_job_post(run_step, finish, 0) > 0)
        return 0;
    is_running = 0;
    return LATER;
}

void script_runner_run_next(void)
{
    const pass_request *next;
    /* A script that does not load ends here, without a job, so the next one can start. */
    while (!is_running && !no_executor && (next = pass_queue_next())) {
        const pass_request wanted = *next;
        const mantra_script *script = script_store_find_content(wanted.inputs.generator);
        if (!script) { /* the script went after the request */
            pass_queue_cancel(wanted.track);
            continue;
        }
        const int32_t r = start(script, &wanted);
        if (r == LATER)
            return; /* the track stays next */
        pass_queue_finish_turn(wanted.track);
        if (r != 0)
            result_fn(&wanted, r, 0);
    }
}
