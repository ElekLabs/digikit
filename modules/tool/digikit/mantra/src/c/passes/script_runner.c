/* script_runner: see script_runner.h. */
#include "script_runner.h"

#include <dk/core/log.h>
#include <dk/platform/job.h>

#include "../generator/generators.h"
#include "script_vm.h"

/* The budget units of one job step. 16 units take about 2 ms at most (finding 250), and a step
 * must take much less than 10 ms. */
#define UNITS_PER_STEP 16u

/* The job's task writes it while a job runs, else the UI task. */
static struct {
    pass_request request;
    uint8_t steps[GENERATOR_MASK_BYTES];
    int started;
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

int script_runner_is_idle(void)
{
    return !is_running && !no_executor;
}

static int32_t load_script(void)
{
    const pass_inputs *inputs = &job.request.inputs;
    const dk_generator_script *script = inputs->generator->script;
    const dk_generator_inputs in = {job.request.pass, inputs->length, job.request.track,
                                    generators_reads_trigs(inputs->generator) ? inputs->trigs : 0};
    return script_vm_start(script->bytes, script->len, inputs->values, &in);
}

static int32_t run_step(void *arg)
{
    (void)arg;
    if (!job.started) {
        const int32_t r = load_script();
        if (r != 0)
            return r;
        job.started = 1;
    }
    const int32_t r = script_vm_step(UNITS_PER_STEP, job.steps);
    if (r == 0)
        generators_play_past_length(job.request.inputs.length, job.steps);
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
}

int32_t script_runner_start(const pass_request *request)
{
    job.request = *request;
    job.started = 0;
    /* After the post, this task must not write `job`. */
    is_running = 1;
    const int32_t id = dk_job_post(run_step, finish, 0);
    if (id > 0)
        return 0;
    is_running = 0;
    return id;
}
