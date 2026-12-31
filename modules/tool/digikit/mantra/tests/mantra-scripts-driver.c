/* Host test of mantra with a script: ticks, results, previews and Freeze. */
#undef NDEBUG
#include "fakes/fake-module.h"

#include "generator/script_reader.h"

/* The module starts, and its first reading of the card ends. */
static void start(void)
{
    load();
    while (!script_reader_revision())
        script_reader_step();
}

static void a_pass_event_runs_no_script_and_the_steps_of_each_track_come_at_the_ticks(void)
{
    reset();
    set_track(0, 1, "wander", 2);
    set_track(3, 1, "wander", 2);
    set_track(5, 1, "wander", 2);
    start();
    ui_ticks(3);
    assert(script_runs == 3 && first_calls == 3);
    ui_ticks(3);
    assert(script_runs == 3 && "nothing changed: no run");
    send_pass_event(4u, 0u);
    send_pass_event(4u, 3u);
    send_pass_event(4u, 5u);
    assert(script_runs == 3 && mask_calls == 0 && "a pass event runs no script");
    ui_ticks(3);
    assert(script_runs == 6 && mask_calls == 3 && mask_pass == 5);
}

/* Each pass ends before every track had a turn, so next pass steps are often outdated.
 * A trig change must still remake pass 0, and next passes must go on. */
static void with_sixteen_short_tracks_both_passes_of_each_are_made_in_time(void)
{
    reset();
    for (uint32_t t = 0; t < TRACKS; ++t)
        set_track(t, 1, "wander", 2);
    track_steps = 2;
    start();
    ui_ticks(TRACKS);
    for (uint32_t t = 0; t < TRACKS; ++t)
        send_pass_event(1u, t);
    assert(first_calls == TRACKS);
    trigs_state.trig[0] = 0xfc; /* every track's trigs change during pass 1 and later */
    uint32_t pass = 1;
    const uint32_t masks_before = mask_calls;
    for (uint32_t i = 0; i < 4u * TRACKS; ++i) {
        if (i % 4u == 0) {
            ++pass;
            for (uint32_t t = 0; t < TRACKS; ++t)
                send_pass_event(pass, t);
        }
        ui_ticks(1);
    }
    assert(first_calls == 2u * TRACKS && "every first pass was made again");
    assert(mask_calls >= masks_before + TRACKS && "and the next passes are still made");
}

static void a_trig_edit_a_mute_or_a_new_length_outdates_the_steps_of_a_script(void)
{
    reset();
    set_track(0, 1, "wander", 2);
    start();
    ui_ticks(2);
    assert(first_calls == 1);
    assert_mask(first_seen, 0x03, 0);
    trigs_state.trig[0] = 0xfc; /* steps 0 and 1 lose their trigs */
    ui_ticks(1);
    assert_mask(first_seen, 0x0c, 0);
    trigs_state.muted[0] = 0x04; /* step 2 is muted: no trig for a script */
    ui_ticks(1);
    assert(first_calls == 3);
    assert_mask(first_seen, 0x18, 0);
    ui_ticks(2);
    assert(first_calls == 3);
    send_pass_event(4u, 0u);
    ui_ticks(1);
    assert(mask_calls == 1 && mask_pass == 5);
    track_steps = 24; /* both passes were made for 16 steps */
    ui_ticks(2);
    assert(mask_calls == 2 && first_calls == 4);
    trigs_result = DK_E_BUSY;
    ui_ticks(2);
    assert(mask_calls == 2 && first_calls == 4 && logs == 0 && "asked again, nothing run");
}

static void a_script_that_fails_is_tried_once_for_each_pass(void)
{
    reset();
    set_track(0, 1, "wander", 2);
    start();
    ui_ticks(1);
    send_pass_event(0u, 0u);
    ui_ticks(1);
    send_pass_event(1u, 0u);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    script_result = -3;
    for (uint32_t p = 2; p < 5; ++p) {
        ui_ticks(3);
        send_pass_event(p, 0u);
    }
    assert(mantra_current_steps(0, &pass, now) && pass == 4);
    assert_mask(now, 0x03, 1);
    assert(mask_calls == 1 && logs == 1);
    assert(script_runs == 2 + 3 && "one try for each pass, not for each UI pass");
    script_result = 0;
    ui_ticks(1);
    assert(mask_calls == 2 && mask_pass == 5);
}

static void the_preview_of_a_script_fills_as_the_ticks_run_jobs(void)
{
    reset();
    set_track(0, 1, "wander", 2);
    start();
    ui_ticks(1);
    send_pass_event(0u, 0u);
    ui_ticks(1); /* passes 0 and 1 are sent */
    uint8_t masks[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    mantra_preview_info got;
    const uint32_t runs = script_runs;
    assert(mantra_preview_steps(0, 8, &got, (uint8_t *)masks, GENERATOR_MASK_BYTES) == DK_OK);
    assert(got.count == 2 && script_runs == runs && "a query runs no script");
    ui_ticks(10);
    assert(mantra_preview_steps(0, 8, &got, (uint8_t *)masks, GENERATOR_MASK_BYTES) == DK_OK);
    assert(got.count == 8 && script_runs == runs + 6);
    assert_mask(masks[7], 0x03, 7);
}

/* Claims track 0 with wander, starts `pass` and leaves the next pass job running. */
static void with_the_next_pass_job_running(uint32_t pass)
{
    reset();
    set_track(0, 1, "wander", 2);
    start();
    ui_ticks(1);
    send_pass_event(pass, 0u);
    mantra_tick();
    assert(job_step);
}

static void an_old_result_is_dropped(void)
{
    with_the_next_pass_job_running(5);
    set_track(0, 0, "wander", 2);
    mantra_sync();
    run_job();
    assert(mask_calls == 0 && owned == 0 && "turned off: released, and nothing sent");

    with_the_next_pass_job_running(5);
    set_track(0, 1, "wander", 3);
    run_job();
    assert(mask_calls == 0 && "made from the values before");
    ui_ticks(2); /* the values changed, so pass 0 is made before the next pass */
    assert(mask_calls == 1 && mask_pass == 6);
    assert_mask(mask_seen, 0x07, 6);

    with_the_next_pass_job_running(5);
    trigs_state.trig[0] = 0xfc;
    run_job();
    assert(mask_calls == 0 && "made from the trigs before");

    with_the_next_pass_job_running(5);
    track_steps = 24;
    run_job();
    assert(mask_calls == 0 && "made for the length before");

    with_the_next_pass_job_running(5);
    send_pass_event(6u, 0u);
    run_job();
    assert(mask_calls == 0 && "too late: pass 6 started, and the current steps stay");
    ui_ticks(1);
    assert(mask_calls == 1 && mask_pass == 7);

    with_the_next_pass_job_running(5);
    send_pass_event(0u, 0u); /* the transport started again */
    run_job();
    assert(mask_calls == 0 && "the pass it was for is not the next one");
}

static void a_freeze_while_a_job_runs_uses_the_playing_steps(void)
{
    with_the_next_pass_job_running(5);
    uint32_t pass;
    uint8_t before[GENERATOR_MASK_BYTES], after[GENERATOR_MASK_BYTES];
    assert(mantra_current_steps(0, &pass, before));
    set_track(0, 0, "wander", 2);
    assert(mantra_freeze(0) == 0 && freeze_calls == 1);
    assert(mantra_current_steps(0, &pass, after) &&
           memcmp(before, after, GENERATOR_MASK_BYTES) == 0);
    run_job();
    ui_ticks(2);
    assert(mask_calls == 0 && owned == 0);
}

int main(void)
{
    a_pass_event_runs_no_script_and_the_steps_of_each_track_come_at_the_ticks();
    with_sixteen_short_tracks_both_passes_of_each_are_made_in_time();
    a_trig_edit_a_mute_or_a_new_length_outdates_the_steps_of_a_script();
    a_script_that_fails_is_tried_once_for_each_pass();
    the_preview_of_a_script_fills_as_the_ticks_run_jobs();
    an_old_result_is_dropped();
    a_freeze_while_a_job_runs_uses_the_playing_steps();
    return 0;
}
