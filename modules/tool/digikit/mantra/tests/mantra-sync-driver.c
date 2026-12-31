/* Host test of mantra: the settings of the tracks become claims and sent steps. */
#undef NDEBUG
#include "fakes/fake-module.h"

#include "generator/name_hash.h"

/* A tick of the UI task, with all the scripts that it asks for run. */
static void tick(uint32_t n)
{
    for (uint32_t i = 0; i < n; ++i) {
        mantra_tick();
        run_scripts();
    }
}

static void a_track_set_on_makes_the_module_claim_it(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(3);
    assert(owned == 1u && "track 0 is owned by the module");
    assert(mantra_active_tracks() == 1u && mantra_taken_tracks() == 0);
}

static void
a_track_that_is_off_is_not_claimed_and_a_generator_the_module_lacks_plays_as_programmed(void)
{
    reset();
    set_track(1, 0, "gravity", 4);
    /* a generator this build lacks: the value stays, the track is not active */
    const uint8_t v[6] = {1, 1, 0xde, 0xad, 0xbe, 0xef};
    fake_settings_plant("t2", v, 6);
    const uint32_t puts = fake_settings.puts;
    load();
    tick(2);
    assert(owned == 0 && claims == 0 && mantra_active_tracks() == 0 && mantra_taken_tracks() == 0);
    assert(fake_settings.puts == puts && "the module writes nothing back");
}

static void the_pass_event_sends_the_generators_steps_for_the_next_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    const uint32_t pass = 5;
    pass_now(pass, 0u);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected(4, pass + 1u, 16, want);
    assert(mask_calls == 1 && mask_track == 0 && mask_pass == pass + 1u);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0);
    /* gravity at density 4 does not play all steps */
    uint8_t all[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    assert(memcmp(mask_seen, all, GENERATOR_MASK_BYTES) != 0);
}

static void the_steps_are_made_for_the_length_of_each_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    track_steps = 12;
    pass_now(5u, 0u);
    expected(4, 6, 12, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && "the length of this pass");
    track_steps = 64;
    pass_now(6u, 0u);
    expected(4, 7, 64, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && "read again in the next pass");
}

static void
a_track_turned_off_is_released_and_one_turned_on_later_is_claimed_whoever_changed_it(void)
{
    reset();
    load();
    tick(2);
    assert(owned == 0 && claims == 0 && "nothing on, no claim");
    set_track(2, 1, "spiral", 2); /* the page */
    tick(1);
    assert(owned == 1u << 2);
    set_track(2, 0, "spiral", 2);
    tick(1);
    assert(owned == 0 && releases == 1 && mantra_active_tracks() == 0);
    /* the device or a project switch writes the key: the next tick applies it */
    const uint32_t h = name_hash("gravity");
    const uint8_t v[6] = {1,         1, (uint8_t)(h >> 24), (uint8_t)(h >> 16), (uint8_t)(h >> 8),
                          (uint8_t)h};
    fake_settings_plant("t5", v, 6);
    tick(1);
    assert(owned == 1u << 5);
}

static void a_track_another_module_has_is_reported_and_claimed_when_it_is_free(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    owner_other = 1;
    load();
    tick(2);
    assert(owned == 0 && mantra_taken_tracks() == 1u && mantra_active_tracks() == 0);
    owner_other = 0;
    tick(1);
    assert(owned == 1u && mantra_taken_tracks() == 0 && mantra_active_tracks() == 1u);
    /* a taken track that is turned off is no longer reported */
    set_track(1, 1, "gravity", 4);
    owner_other = 1;
    tick(1);
    assert(mantra_taken_tracks() == 2u);
    set_track(1, 0, "gravity", 4);
    tick(1);
    assert(mantra_taken_tracks() == 0);
}

static void the_state_reports_the_pass_and_the_playing_steps(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    uint32_t pass = 99;
    uint8_t mask[GENERATOR_MASK_BYTES];
    assert(!mantra_current_steps(0, &pass, mask) && "no pass started yet");
    pass_now(5u, 0u);
    pass_now(6u, 0u);
    assert(mantra_current_steps(0, &pass, mask) && pass == 6);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected(4, 6, 16, want);
    assert(memcmp(mask, want, GENERATOR_MASK_BYTES) == 0 &&
           "the steps sent in pass 5 play in pass 6");
    assert(!mantra_current_steps(1, &pass, mask));
}

/* A stopped transport plays pass 0 next, so "now" shows pass 0.
 * A paused transport stays in its pass. */
static void a_stopped_transport_shows_pass_0_and_a_paused_one_its_current_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    pass_now(5u, 0u);
    pass_now(6u, 0u);
    uint32_t pass = 99;
    uint8_t now[GENERATOR_MASK_BYTES], want[GENERATOR_MASK_BYTES];
    position_result = 0;
    position_step = 3;
    assert(mantra_current_steps(0, &pass, now) && pass == 6 &&
           "playing or paused: the current pass");
    assert(mantra_position(0) == 3 && "and the step it stands on");
    position_result = DK_E_STATE;
    assert(mantra_position(0) == -1 && "stopped: no position");
    assert(mantra_current_steps(0, &pass, now) && pass == 0 && "stopped: the first pass");
    expected(4, 0, 16, want);
    assert(memcmp(now, want, GENERATOR_MASK_BYTES) == 0 &&
           "its steps are the ones sent for pass 0");
    position_result = DK_E_BUSY;
    assert(mantra_position(0) == -1 && "no pattern now: no position");
    assert(mantra_current_steps(0, &pass, now) && pass == 6 && "which is not a stop");
    page_result = 3;
    assert(mantra_pattern_page() == 3);
    page_result = DK_E_BUSY;
    assert(mantra_pattern_page() == DK_E_BUSY && "no page is the sequencer's status, not page 0");
}

static void an_edit_of_an_active_track_is_sent_at_once_and_plays_in_the_next_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    pass_now(5u, 0u); /* sends pass 6 with density 4 */
    assert(mask_calls == 1 && mask_pass == 6);
    uint8_t want[GENERATOR_MASK_BYTES], old[GENERATOR_MASK_BYTES];
    expected(4, 6, 16, old);
    set_track(0, 1, "gravity", 8); /* the page, or the device */
    tick(1);
    assert(mask_calls == 2 && mask_track == 0 && mask_pass == 6 &&
           "the steps already sent are replaced");
    expected(8, 6, 16, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && memcmp(want, old, 16) != 0);
    tick(3);
    assert(mask_calls == 2 && "nothing changed: nothing is sent again");
    pass_now(6u, 0u);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    assert(mantra_current_steps(0, &pass, now) && pass == 6 &&
           memcmp(now, want, GENERATOR_MASK_BYTES) == 0 && "the edit plays in the next pass");
}

static void an_edit_before_the_first_pass_sends_no_next_pass_and_the_page_shows_all_steps(void)
{
    reset();
    load();
    set_track(0, 1, "gravity", 4);
    tick(1); /* claimed */
    set_track(0, 1, "gravity", 8);
    tick(1);
    assert(mask_calls == 0 && "no pass started yet: there is no next pass");
    assert(first_calls == 2 && "the pass 0 steps follow the edit");
    uint8_t all[GENERATOR_MASK_BYTES], want[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    pass_now(40u, 0u);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    assert(mantra_current_steps(0, &pass, now) && pass == 40 && memcmp(now, all, 16) == 0 &&
           "a claimed track has no steps for pass 40: all steps stay");
    expected(8, 41, 16, want);
    assert(mask_pass == 41 && memcmp(mask_seen, want, 16) == 0);
}

static void a_claimed_track_sends_pass_0_before_any_pass_and_while_stopped(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected(4, 0, 16, want);
    assert(first_calls == 1 && memcmp(first_seen, want, GENERATOR_MASK_BYTES) == 0);
    assert(mask_calls == 0 && "no pass started: nothing for pass 1 yet");
    tick(5);
    assert(first_calls == 1 && "settings and length are the same: the service keeps it");
}

static void an_edit_or_a_new_length_while_stopped_replaces_the_pass_0_steps(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    set_track(0, 1, "gravity", 8);
    tick(1);
    expected(8, 0, 16, want);
    assert(first_calls == 2 && memcmp(first_seen, want, GENERATOR_MASK_BYTES) == 0);
    track_steps = 12;
    tick(1);
    expected(8, 0, 12, want);
    assert(first_calls == 3 && memcmp(first_seen, want, GENERATOR_MASK_BYTES) == 0 &&
           "the pattern got shorter");
    tick(3);
    assert(first_calls == 3);
    /* released and claimed again: the sequencer dropped the steps, so they are sent again */
    set_track(0, 0, "gravity", 8);
    tick(1);
    set_track(0, 1, "gravity", 8);
    tick(1);
    assert(first_calls == 4);
}

static void no_length_or_refused_steps_are_tried_again_in_the_next_sync(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    track_result = DK_E_BUSY;
    load();
    ui_ticks(3);
    assert(owned == 1u && first_calls == 0 && "claimed, but no pattern to measure");
    track_result = 0;
    ui_ticks(1);
    assert(first_calls == 1);
    const uint32_t runs = script_runs;
    mask_result = DK_E_CONTEXT;
    set_track(0, 1, "gravity", 8);
    ui_ticks(5);
    assert(first_calls == 1 && script_runs == runs + 1 && "refused each time: one run");
    mask_result = 0;
    ui_ticks(3);
    assert(first_calls == 2 && script_runs == runs + 1 && "then taken: the same run");
}

static void a_script_that_reads_no_trigs_asks_for_none(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    tick(1);
    assert(first_calls == 1 && trigs_asked == 0 && script_runs == 1);
}

int main(void)
{
    a_track_set_on_makes_the_module_claim_it();
    a_track_that_is_off_is_not_claimed_and_a_generator_the_module_lacks_plays_as_programmed();
    the_pass_event_sends_the_generators_steps_for_the_next_pass();
    the_steps_are_made_for_the_length_of_each_pass();
    a_track_turned_off_is_released_and_one_turned_on_later_is_claimed_whoever_changed_it();
    a_track_another_module_has_is_reported_and_claimed_when_it_is_free();
    the_state_reports_the_pass_and_the_playing_steps();
    a_stopped_transport_shows_pass_0_and_a_paused_one_its_current_pass();
    an_edit_of_an_active_track_is_sent_at_once_and_plays_in_the_next_pass();
    an_edit_before_the_first_pass_sends_no_next_pass_and_the_page_shows_all_steps();
    a_claimed_track_sends_pass_0_before_any_pass_and_while_stopped();
    an_edit_or_a_new_length_while_stopped_replaces_the_pass_0_steps();
    no_length_or_refused_steps_are_tried_again_in_the_next_sync();
    a_script_that_reads_no_trigs_asks_for_none();
    return 0;
}
