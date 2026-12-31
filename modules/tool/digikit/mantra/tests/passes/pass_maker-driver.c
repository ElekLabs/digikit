/* Host test of pass_maker over a fake job queue and script: no sequencer and no tracks. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include "fakes/fake-jobs.h"
#include "fakes/fake-log.h"

#include "generator/generators.h"
#include "passes/pass_maker.h"

static uint32_t made_count;
static pass_request made;
static uint8_t made_steps[GENERATOR_MASK_BYTES];
/* Called inside the next result; 0 for none. */
static void (*made_probe)(void);
static const uint8_t current[GENERATOR_MASK_BYTES] = {0x81, 0x42};

static void on_made(const pass_request *request, int32_t status,
                    const uint8_t steps[GENERATOR_MASK_BYTES])
{
    ++made_count;
    void (*probe)(void) = made_probe;
    made_probe = 0;
    if (probe)
        probe();
    made = *request;
    if (status == 0)
        memcpy(made_steps, steps, GENERATOR_MASK_BYTES);
}

static void read_current(uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    (void)track;
    memcpy(out, current, GENERATOR_MASK_BYTES);
}

static void begin(void)
{
    fake_jobs_reset();
    fake_log_reset();
    made_count = 0;
    made_probe = 0;
    pass_maker_init(on_made, read_current);
}

static uint32_t id_of(const char *generator)
{
    return generators_id(generators_find_name(generator));
}

/* A request for wander (2 hits) or gravity, with trigs on steps 0 to 7. */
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
    uint8_t steps[GENERATOR_MASK_BYTES];
    assert(pass_maker_request(&r, steps) == !generators_find_id(r.inputs.generator)->script);
}

static void a_c_generator_makes_the_steps_at_once_with_no_job(void)
{
    begin();
    const pass_request r = wanted("gravity", 0, 3);
    uint8_t steps[GENERATOR_MASK_BYTES], want[GENERATOR_MASK_BYTES];
    assert(pass_maker_request(&r, steps) == 1);
    generators_make_steps(generators_find_name("gravity"), r.inputs.values, 3, 16, 0, want);
    assert(memcmp(steps, want, sizeof want) == 0);
    pass_maker_run_next();
    assert(posts == 0 && made_count == 0);
}

static void scripts_run_one_job_at_a_time_and_in_turn(void)
{
    begin();
    ask("wander", 5, 1);
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    assert(posts == 0 && "a request runs nothing");
    pass_maker_run_next();
    pass_maker_run_next();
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
    pass_maker_run_next();
    run_job();
    run_job();
    assert(made_count == 1 && made.pass == 2);
    ask("wander", 0, 3);
    pass_maker_cancel(0);
    pass_maker_run_next();
    assert(script_runs == 1);
}

static void ask_again_and_run(void)
{
    ask("wander", 0, 9);
    pass_maker_run_next();
}

static void the_request_of_a_result_stays_while_the_next_run_starts(void)
{
    begin();
    ask("wander", 0, 1);
    pass_maker_run_next();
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
        pass_maker_run_next();
    assert(script_runs == 0 && logs == 0);
    post_result = 0;
    pass_maker_run_next();
    run_job();
    run_job();
    assert(script_runs == 2 && script_tracks[0] == 0 && script_tracks[1] == 3);
}

static void with_no_task_to_run_a_job_scripts_do_not_run_and_c_generators_go_on(void)
{
    begin();
    no_executor = 1;
    ask("wander", 0, 1);
    pass_maker_run_next();
    run_job();
    assert(posts == 1 && script_runs == 0 && made_count == 0 && logs == 1);
    ask("wander", 0, 1);
    pass_maker_run_next();
    assert(posts == 1 && "not asked again");
    ask("gravity", 1, 1);
}

static void a_cancelled_job_gives_no_result_and_logs_nothing(void)
{
    begin();
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    pass_maker_run_next();
    cancelled = 1;
    run_job();
    assert(made_count == 0 && logs == 0 && posts == 1 && "no next run");
}

/* The preview of passes `first` to `end` - 1 of track 0, as far as it is ready. */
static uint32_t ready_passes(const pass_inputs *inputs, uint32_t first, uint32_t end,
                             uint8_t masks[][GENERATOR_MASK_BYTES])
{
    uint32_t n = 0;
    for (; first + n < end; ++n) {
        const pass_request r = {.inputs = *inputs, .pass = first + n};
        if (!pass_maker_preview(&r, end, masks[n]))
            break;
    }
    return n;
}

static void the_preview_of_a_script_runs_none_and_fills_as_jobs_make_the_passes(void)
{
    begin();
    pass_inputs inputs = wanted("wander", 0, 0).inputs;
    uint8_t masks[8][GENERATOR_MASK_BYTES];
    assert(ready_passes(&inputs, 0, 8, masks) == 0 && posts == 0 && "the preview runs no script");
    pass_maker_run_next();
    run_job();
    run_job();
    assert(ready_passes(&inputs, 0, 8, masks) == 2);
    for (uint32_t i = 0; i < 10; ++i)
        run_job();
    assert(script_runs == 8 && "the passes wanted, each made once");
    assert(ready_passes(&inputs, 0, 8, masks) == 8);
    assert(masks[7][0] == 0x03 && masks[7][1] == 7);
    inputs.trigs[0] = 0xfc;
    assert(ready_passes(&inputs, 0, 8, masks) == 0 && "made from other trigs: forgotten");
    ask("wander", 2, 1);
    pass_maker_run_next();
    run_job();
    assert(script_tracks[(script_runs - 1) % 64u] == 2 && "a waiting track goes first");
}

static void a_preview_pass_whose_script_fails_has_the_current_steps(void)
{
    begin();
    const pass_inputs inputs = wanted("wander", 0, 0).inputs;
    uint8_t masks[1][GENERATOR_MASK_BYTES];
    assert(ready_passes(&inputs, 0, 1, masks) == 0);
    script_result = -3;
    pass_maker_run_next();
    run_job();
    assert(ready_passes(&inputs, 0, 1, masks) == 1 &&
           memcmp(masks[0], current, sizeof current) == 0);
    assert(made_count == 0);
}

static void a_script_that_does_not_load_gives_its_error_with_no_job(void)
{
    begin();
    ask("wander", 0, 1);
    ask("wander", 3, 1);
    script_load_result = -2;
    pass_maker_run_next();
    assert(made_count == 2 && made.track == 3 && posts == 0 && "both end, and no job");
    pass_maker_run_next();
    assert(made_count == 2 && "not tried again");
}

int main(void)
{
    a_script_that_does_not_load_gives_its_error_with_no_job();
    a_c_generator_makes_the_steps_at_once_with_no_job();
    scripts_run_one_job_at_a_time_and_in_turn();
    a_new_request_replaces_the_waiting_one_and_a_cancel_removes_it();
    the_request_of_a_result_stays_while_the_next_run_starts();
    when_all_job_entries_are_taken_the_track_stays_next_and_nothing_is_logged();
    with_no_task_to_run_a_job_scripts_do_not_run_and_c_generators_go_on();
    a_cancelled_job_gives_no_result_and_logs_nothing();
    the_preview_of_a_script_runs_none_and_fills_as_jobs_make_the_passes();
    a_preview_pass_whose_script_fails_has_the_current_steps();
    return 0;
}
