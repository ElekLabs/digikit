/* Host test of script_runner over a fake job queue and script: no sequencer and no tracks. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include "fakes/fake-jobs.h"
#include "fakes/fake-log.h"

#include "generator/script_store.h"
#include "passes/pass_queue.h"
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
    pass_queue_init();
    script_runner_init(on_made);
}

static uint32_t id_of(const char *generator)
{
    return script_store_find_name(generator)->content;
}

/* A request for a script with 2 as its first value and trigs on steps 0 to 7. */
static pass_request wanted(const char *generator, uint32_t track, uint32_t pass)
{
    pass_request r = {.track = track, .pass = pass, .slot = pass ? NEXT_PASS : FIRST_PASS};
    r.inputs = (pass_inputs){.generator = id_of(generator), .length = 16};
    r.inputs.values[0] = 2;
    r.inputs.trigs[0] = 0xff;
    return r;
}

static void ask(const char *generator, uint32_t track, uint32_t pass)
{
    const pass_request r = wanted(generator, track, pass);
    pass_queue_put(&r);
}

static void scripts_run_one_job_at_a_time_and_in_turn(void)
{
    begin();
    ask("wander", 5, 1);
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    assert(posts == 0 && "a request runs nothing");
    script_runner_run_next();
    script_runner_run_next();
    assert(posts == 1);
    for (uint32_t i = 1; i <= 3; ++i) {
        run_job(); /* the end of a run starts the next one */
        assert(made_count == i && script_runs == i);
    }
    run_job();
    assert(script_runs == 3 && script_tracks[0] == 0 && script_tracks[1] == 3 &&
           script_tracks[2] == 5);
}

static void a_new_request_replaces_the_waiting_one_and_a_cancel_removes_it(void)
{
    begin();
    ask("wander", 0, 1);
    ask("wander", 0, 2);
    script_runner_run_next();
    run_job();
    run_job();
    assert(made_count == 1 && made.pass == 2);
    ask("wander", 0, 3);
    pass_queue_cancel(0);
    script_runner_run_next();
    assert(script_runs == 1);
}

static void ask_again_and_run(void)
{
    ask("wander", 0, 9);
    script_runner_run_next();
}

static void the_request_of_a_result_stays_while_the_next_run_starts(void)
{
    begin();
    ask("wander", 0, 1);
    script_runner_run_next();
    made_probe = ask_again_and_run;
    run_job();
    assert(made.pass == 1 && "not the request of the run that started");
}

static void when_all_job_entries_are_taken_the_track_stays_next_and_nothing_is_logged(void)
{
    begin();
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    post_result = DK_E_BUSY;
    for (uint32_t i = 0; i < 5; ++i)
        script_runner_run_next();
    assert(script_runs == 0 && logs == 0);
    post_result = 0;
    script_runner_run_next();
    run_job();
    run_job();
    assert(script_runs == 2 && script_tracks[0] == 0 && script_tracks[1] == 3);
}

static void with_no_task_to_run_a_job_scripts_do_not_run(void)
{
    begin();
    no_executor = 1;
    ask("wander", 0, 1);
    script_runner_run_next();
    run_job();
    assert(posts == 1 && script_runs == 0 && made_count == 0 && logs == 1);
    ask("wander", 0, 1);
    script_runner_run_next();
    assert(posts == 1 && "not asked again");
}

static void a_cancelled_job_gives_no_result_and_logs_nothing(void)
{
    begin();
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    script_runner_run_next();
    cancelled = 1;
    run_job();
    assert(made_count == 0 && logs == 0 && posts == 1 && "no next run");
}

static void a_script_that_does_not_load_gives_its_error_with_no_job(void)
{
    begin();
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    script_load_result = -2;
    script_runner_run_next();
    assert(made_count == 2 && made.track == 3 && posts == 0 && "both end, and no job");
    script_runner_run_next();
    assert(made_count == 2 && "not tried again");
}

int main(void)
{
    a_script_that_does_not_load_gives_its_error_with_no_job();
    scripts_run_one_job_at_a_time_and_in_turn();
    a_new_request_replaces_the_waiting_one_and_a_cancel_removes_it();
    the_request_of_a_result_stays_while_the_next_run_starts();
    when_all_job_entries_are_taken_the_track_stays_next_and_nothing_is_logged();
    with_no_task_to_run_a_job_scripts_do_not_run();
    a_cancelled_job_gives_no_result_and_logs_nothing();
    return 0;
}
