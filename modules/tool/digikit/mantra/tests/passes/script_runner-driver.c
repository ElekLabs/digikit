/* Host test of script_runner over a fake job queue and script: no sequencer and no tracks. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include "fakes/fake-jobs.h"
#include "fakes/fake-log.h"

#include "generator/script_store.h"
#include "passes/script_runner.h"

static uint32_t made_count;
static pass_request made;
/* Called inside the next result; 0 for none. */
static void (*made_probe)(void);

static void on_made(const pass_request *request, int32_t status,
                    const uint8_t steps[GENERATOR_MASK_BYTES])
{
    ++made_count;
    void (*probe)(void) = made_probe;
    made_probe = 0;
    if (probe)
        probe();
    (void)status;
    (void)steps;
    made = *request;
}

static void begin(void)
{
    fake_jobs_reset();
    fake_log_reset();
    script_store_init();
    made_count = 0;
    made_probe = 0;
    script_runner_init(on_made);
}

/* Asks for a run of wander with 2 as its first value and trigs on steps 0 to 7. */
static int32_t start(uint32_t track, uint32_t pass)
{
    const mantra_script *script = script_store_find_name("wander");
    pass_request r = {.track = track, .pass = pass};
    r.inputs = (pass_inputs){.script_hash = script->script_hash, .length = 16};
    r.inputs.values[0] = 2;
    r.inputs.trigs[0] = 0xff;
    return script_runner_start(script, &r);
}

static void a_run_gives_its_request_and_then_the_runner_is_idle(void)
{
    begin();
    assert(script_runner_is_idle() && start(5, 1) == 0);
    assert(!script_runner_is_idle() && posts == 1);
    run_job();
    assert(made_count == 1 && made.track == 5 && made.pass == 1 && script_runner_is_idle());
}

static void start_again(void)
{
    assert(start(0, 9) == 0);
}

static void the_request_of_a_result_stays_while_the_next_run_starts(void)
{
    begin();
    assert(start(0, 1) == 0);
    made_probe = start_again;
    run_job();
    assert(made.pass == 1 && "not the request of the run that started");
}

static void when_all_job_entries_are_taken_the_run_is_for_later_and_nothing_is_logged(void)
{
    begin();
    post_result = DK_E_BUSY;
    assert(start(0, 1) == SCRIPT_RUNNER_LATER);
    assert(script_runner_is_idle() && script_runs == 0 && logs == 0);
}

static void with_no_task_to_run_a_job_scripts_do_not_run(void)
{
    begin();
    no_executor = 1;
    assert(start(0, 1) == 0);
    run_job();
    assert(script_runs == 0 && made_count == 0 && logs == 1);
    assert(!script_runner_is_idle() && "not asked again");
}

static void a_cancelled_job_gives_no_result_and_logs_nothing(void)
{
    begin();
    assert(start(0, 1) == 0);
    cancelled = 1;
    run_job();
    assert(made_count == 0 && logs == 0);
}

static void a_script_that_does_not_load_gives_its_error_with_no_job(void)
{
    begin();
    script_load_result = -2;
    assert(start(0, 1) == -2 && posts == 0 && made_count == 0 && script_runner_is_idle());
}

int main(void)
{
    a_run_gives_its_request_and_then_the_runner_is_idle();
    the_request_of_a_result_stays_while_the_next_run_starts();
    when_all_job_entries_are_taken_the_run_is_for_later_and_nothing_is_logged();
    with_no_task_to_run_a_job_scripts_do_not_run();
    a_cancelled_job_gives_no_result_and_logs_nothing();
    a_script_that_does_not_load_gives_its_error_with_no_job();
    return 0;
}
