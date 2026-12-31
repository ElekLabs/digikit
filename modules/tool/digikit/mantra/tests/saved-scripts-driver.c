/* Host test of mantra with saved scripts: the module over the fake services and card, with the
 * reader and the interpreter of script_vm/. "first" plays the first `hits` trigs, "last" the last
 * `hits` steps of the track. */
#undef NDEBUG
#define FAKE_JOBS_REAL_VM
#include "fakes/fake-module.h"

#include "fakes/fake-card-files.h"
#include "generator/script_reader.h"
#include "generator/script_store.h"
#include "passes/script_runner.h"

#define SCRIPT "My script"
#define FILE_NAME SCRIPT ".script"

static void ticks_until_read(void)
{
    const uint32_t revision = script_reader_revision();
    for (uint32_t i = 0; script_reader_revision() == revision; ++i) {
        assert(i < 100);
        ui_ticks(1);
    }
    ui_ticks(2);
}

static void load_scripts(void)
{
    script_reader_request();
    ticks_until_read();
}

static void assert_bytes(const uint8_t mask[GENERATOR_MASK_BYTES], uint32_t low, uint32_t high)
{
    assert(mask[0] == low && mask[1] == high);
}

/* Track 0 plays the script with 2 hits, and its pass 0 steps are sent. */
static void playing(const char *fixture)
{
    put_file(FILE_NAME, fixture);
    reset();
    load();
    ticks_until_read();
    set_track(0, 1, SCRIPT, 2);
    ui_ticks(2);
    assert(owned == 1u && first_calls == 1);
}

static void a_setting_waits_for_its_script(void)
{
    playing("first.script");
    assert_bytes(first_seen, 0x03, 0);
    uint8_t before[1024], after[1024];
    const int32_t n = fake_settings_bytes("t0", before);
    fake_sequencer_reset(); /* a restart: the settings stay */
    load();
    track_setting s;
    track_settings_read(0, &s);
    assert(!s.generator && s.gone && s.on);
    ticks_until_read();
    assert(owned == 1u && first_calls == 1);
    assert_bytes(first_seen, 0x03, 0);
    assert(fake_settings_bytes("t0", after) == n && memcmp(before, after, (size_t)n) == 0);
}

static void a_new_file_plays_from_the_next_pass(void)
{
    playing("first.script");
    send_pass_event(1u, 0u);
    ui_ticks(2);
    assert(mask_pass == 2);
    assert_bytes(mask_seen, 0x03, 0);
    put_file(FILE_NAME, "last.script");
    load_scripts();
    assert(owned == 1u && releases == 0 && "no restart");
    assert(mask_pass == 2);
    assert_bytes(mask_seen, 0x00, 0xc0);
    assert_bytes(first_seen, 0x00, 0xc0);
}

/* A job for pass 2 waits to run. */
static void with_a_job_waiting(void)
{
    playing("first.script");
    send_pass_event(1u, 0u);
    mantra_tick();
    assert(job_step);
}

/* A reading while the job waits: mantra_tick only. */
static void read_under_the_job(void)
{
    const uint32_t revision = script_reader_revision();
    script_reader_request();
    for (uint32_t i = 0; script_reader_revision() == revision; ++i) {
        assert(i < 100 && job_step);
        mantra_tick();
    }
}

static uint8_t run_steps[GENERATOR_MASK_BYTES];
static int32_t run_status;

static void keep_result(const pass_request *request, int32_t status,
                        const uint8_t steps[GENERATOR_MASK_BYTES])
{
    (void)request;
    run_status = status;
    memcpy(run_steps, steps, GENERATOR_MASK_BYTES);
}

/* The block of the run's script is freed and used again before the job runs. */
static void a_run_gives_its_steps_after_its_script_went(void)
{
    playing("first.script");
    pass_request request = {.inputs = {.length = 16, .values = {2}}, .pass = 1};
    memset(request.inputs.trigs, 0xff, sizeof request.inputs.trigs);
    script_runner_init(keep_result);
    run_status = -1;
    assert(script_runner_start(script_store_find_name(SCRIPT), &request) == 0);
    script_store_clear();
    put_file(FILE_NAME, "last.script");
    read_under_the_job();
    run_job();
    assert(run_status == 0);
    assert_bytes(run_steps, 0x03, 0);
}

static void a_late_result_of_an_old_script_is_dropped(void)
{
    with_a_job_waiting();
    put_file(FILE_NAME, "last.script");
    read_under_the_job();
    const uint32_t masks = mask_calls;
    run_job();
    assert(mask_calls == masks && "nothing of the old script is sent");
    ui_ticks(3);
    assert(mask_pass == 2);
    assert_bytes(mask_seen, 0x00, 0xc0);
}

static void a_script_deleted_during_a_run_gives_no_result(void)
{
    with_a_job_waiting();
    remove_file(FILE_NAME);
    read_under_the_job();
    assert(owned == 0);
    const uint32_t masks = mask_calls, posted = posts;
    run_job();
    ui_ticks(3);
    assert(mask_calls == masks && posts == posted && !job_step);
}

static void a_preview_follows_the_new_file(void)
{
    playing("first.script");
    send_pass_event(1u, 0u);
    ui_ticks(2);
    uint8_t masks[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first, length;
    assert(preview_of(0, 4, &first, &length, (uint8_t *)masks, GENERATOR_MASK_BYTES) == DK_OK);
    put_file(FILE_NAME, "last.script");
    load_scripts();
    assert(preview_of(0, 4, &first, &length, (uint8_t *)masks, GENERATOR_MASK_BYTES) == DK_OK);
    ui_ticks(8);
    assert(preview_of(0, 4, &first, &length, (uint8_t *)masks, GENERATOR_MASK_BYTES) == DK_OK);
    assert_bytes(masks[3], 0x00, 0xc0);
}

static void with_no_file_the_track_plays_all_trigs_and_keeps_its_values(void)
{
    playing("first.script");
    uint8_t before[1024], after[1024];
    const int32_t n = fake_settings_bytes("t0", before);
    remove_file(FILE_NAME);
    load_scripts();
    assert(owned == 0 && releases == 1);
    assert(fake_settings_bytes("t0", after) == n && memcmp(before, after, (size_t)n) == 0);
    put_bytes(FILE_NAME, "first.script", 20);
    load_scripts();
    assert(owned == 0 && "damaged");
    put_file(FILE_NAME, "first.script");
    load_scripts();
    assert(owned == 1u && first_calls == 2);
    assert_bytes(first_seen, 0x03, 0);
}

static void values_that_a_new_file_does_not_declare_stay(void)
{
    playing("two.script");
    const mantra_script *g = script_store_find_name(SCRIPT);
    assert(g->declared.param_count == 2 && strcmp(g->declared.params[0].name, "shift") == 0);
    track_set_result r;
    assert(track_settings_set_param(0, 1, g, 0, 5, track_settings_track_revision(0), &r) == DK_OK);
    put_file(FILE_NAME, "first.script");
    load_scripts();
    g = script_store_find_name(SCRIPT);
    assert(g->declared.param_count == 1);
    assert(track_settings_set_param(0, 1, g, 0, 3, track_settings_track_revision(0), &r) == DK_OK);
    assert(r == TRACK_SET_WRITTEN);
    put_file(FILE_NAME, "two.script");
    load_scripts();
    track_setting s;
    track_settings_read(0, &s);
    assert(s.generator && s.values[0] == 5 && s.values[1] == 3);
}

int main(int argc, char **argv)
{
    open_card(argc, argv);
    a_setting_waits_for_its_script();
    a_new_file_plays_from_the_next_pass();
    a_run_gives_its_steps_after_its_script_went();
    a_late_result_of_an_old_script_is_dropped();
    a_script_deleted_during_a_run_gives_no_result();
    a_preview_follows_the_new_file();
    with_no_file_the_track_plays_all_trigs_and_keeps_its_values();
    values_that_a_new_file_does_not_declare_stay();
    return 0;
}
