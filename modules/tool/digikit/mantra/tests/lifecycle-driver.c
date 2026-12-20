/* Host driver for the lifecycle of digikit/mantra: its own C (mantra.c, the track settings, the generators) over fake imports of the SDK. It checks what the module does with the sequencer service and the settings, with no
 * firmware: a track set on makes the module claim it, the pass event makes it publish the next pass's mask (the generator's, for those settings), a track set off releases it, a track another module owns is reported, and the
 * preview is the masks the following passes publish. The fake service has the contract of sdk/decl/imports/sequencer.toml: a claim is refused for a track the device lacks or another owner holds, a mask only for an owned
 * track. The byte store behind the settings is fake-settings.h. Aborts on the first failure. */
#include "fake-settings.h"

#include "../src/c/generators.h"
#include "../src/c/mantra.h"
#include "../src/c/name_hash.h"
#include "../src/c/track_settings.h"

#define TRACKS 16u

#include "fake-sequencer.h"

static void reset(void)
{
    fake_settings_reset();
    /* the settings are the module's own owner: tracks set before the module loads are what an earlier boot left */
    track_settings_init(&fake_settings, TRACKS);
    track_result = 0;
    track_steps = 16;
    length_asked = 0;
    position_result = 0;
    position_step = 0;
    page_result = 0;
    logs = 0;
    owned = claims = releases = mask_calls = first_calls = 0;
    owner_other = 0;
    claim_result = 0;
    mask_result = 0;
    pass_fn = 0;
}

static void load(void)
{
    assert(mantra_start((dk_module_ctx *)1) == DK_OK);
    assert(pass_fn && "the module hears the passes of its tracks");
}

/* The UI task runs the module's tick (mantra_sync) once each pass. */
static void ui_passes(uint32_t n)
{
    for (uint32_t i = 0; i < n; ++i)
        mantra_sync();
}

/* What a user does on the page: turn `track` on or off with `generator` and its first value (density). */
static void set_track(uint32_t track, uint32_t on, const char *generator, int32_t density)
{
    const int32_t values[1] = {density};
    track_set_result r;
    assert(track_settings_set(track, on, generators_find_name(generator), values, 1,
                              track_settings_track_revision(track), &r) == DK_OK);
}

/* The mask the generator makes for these settings: what the pass event must publish. */
static void expected(const char *generator, int32_t density, uint32_t pass, uint32_t length,
                     uint32_t track, uint8_t out[GENERATOR_MASK_BYTES])
{
    const int32_t values[GENERATOR_MAX_PARAMS] = {density, 0, 0, 0};
    generators_mask(generators_find_name(generator), values, pass, length, track, out);
}

/* The service's pass event for `track` at `pass`, as the callback is given it (pass << 4 | track). */
static void tell_pass(uint32_t pass, uint32_t track)
{
    pass_fn(pass_arg, pass << 4 | track);
}

static void a_track_set_on_makes_the_module_claim_it(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(3);
    assert(owned == 1u && "track 0 is owned by the module");
    assert(mantra_driven() == 1u && mantra_blocked() == 0);
}

static void
a_track_that_is_off_is_not_claimed_and_a_generator_the_module_lacks_plays_as_programmed(void)
{
    reset();
    set_track(1, 0, "gravity", 4);
    /* on, with a generator this build does not have: the value is kept, the track is not driven */
    const uint8_t v[6] = {1, 1, 0xde, 0xad, 0xbe, 0xef};
    fake_settings_plant("t2", v, 6);
    const uint32_t puts = fake_settings.puts;
    load();
    ui_passes(2);
    assert(owned == 0 && claims == 0 && mantra_driven() == 0 && mantra_blocked() == 0);
    assert(fake_settings.puts == puts && "the module writes nothing back");
}

static void the_pass_event_publishes_the_generators_mask_for_the_next_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    const uint32_t pass = 5;
    tell_pass(pass, 0u);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 4, pass + 1u, 16, 0, want);
    assert(mask_calls == 1 && mask_track == 0 && mask_pass == pass + 1u);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0);
    /* gravity at density 4 rests steps: the mask is no all-steps mask */
    uint8_t all[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    assert(memcmp(mask_seen, all, GENERATOR_MASK_BYTES) != 0);
}

static void the_mask_is_made_for_the_length_the_firmware_gives_each_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    length_asked = 0;
    track_steps = 12;
    tell_pass(5u, 0u);
    expected("gravity", 4, 6, 12, 0, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && "the length of this pass");
    track_steps = 64;
    tell_pass(6u, 0u);
    expected("gravity", 4, 7, 64, 0, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && "read again in the next pass");
    assert(length_asked == 2);
}

static void a_device_without_a_track_length_gets_sixteen_steps(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    track_result = DK_E_NOT_FOUND;
    track_steps = 40; /* not read: the call failed */
    tell_pass(5u, 0u);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 4, 6, 16, 0, want);
    assert(mask_calls == 1 && memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0);
}

static void a_pass_the_service_cannot_measure_now_publishes_nothing_and_asks_again_at_the_next(void)
{
    const int32_t not_now[] = {DK_E_BUSY, DK_E_RANGE};
    for (unsigned i = 0; i < sizeof not_now / sizeof not_now[0]; ++i) {
        reset();
        set_track(0, 1, "gravity", 4);
        load();
        ui_passes(1);
        track_result = not_now[i];
        tell_pass(5u, 0u);
        assert(mask_calls == 0 && logs == 0 && "no mask, and nothing to log: it is asked again");
        track_result = 0;
        tell_pass(6u, 0u);
        assert(mask_calls == 1 && "the next pass is measured and published");
    }
}

static void a_length_call_refused_for_good_publishes_nothing_and_is_logged_once(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    track_result = DK_E_CONTRACT;
    tell_pass(5u, 0u);
    tell_pass(6u, 0u);
    tell_pass(7u, 0u);
    assert(mask_calls == 0 && logs == 1);
}

static void
a_track_turned_off_is_released_and_one_turned_on_later_is_claimed_whoever_changed_it(void)
{
    reset();
    load();
    ui_passes(2);
    assert(owned == 0 && claims == 0 && "nothing on, no claim");
    set_track(2, 1, "spiral", 2); /* the page */
    ui_passes(1);
    assert(owned == 1u << 2);
    set_track(2, 0, "spiral", 2);
    ui_passes(1);
    assert(owned == 0 && releases == 1 && mantra_driven() == 0);
    /* the device or a project switch puts a value under the key: the next pass follows it */
    const uint32_t h = name_hash("gravity");
    const uint8_t v[6] = {1,         1, (uint8_t)(h >> 24), (uint8_t)(h >> 16), (uint8_t)(h >> 8),
                          (uint8_t)h};
    fake_settings_plant("t5", v, 6);
    ui_passes(1);
    assert(owned == 1u << 5);
}

static void a_track_another_module_owns_is_reported_and_claimed_when_it_is_free(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    owner_other = 1;
    load();
    ui_passes(2);
    assert(owned == 0 && mantra_blocked() == 1u && mantra_driven() == 0);
    owner_other = 0;
    ui_passes(1);
    assert(owned == 1u && mantra_blocked() == 0 && mantra_driven() == 1u);
    /* a blocked track that is turned off is no longer reported */
    set_track(1, 1, "gravity", 4);
    owner_other = 1;
    ui_passes(1);
    assert(mantra_blocked() == 2u);
    set_track(1, 0, "gravity", 4);
    ui_passes(1);
    assert(mantra_blocked() == 0);
}

static void the_pass_and_the_mask_in_force_are_what_the_state_reports(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    uint32_t pass = 99;
    uint8_t mask[GENERATOR_MASK_BYTES];
    assert(!mantra_now(0, &pass, mask) && "no pass heard yet");
    tell_pass(5u, 0u);
    tell_pass(6u, 0u);
    assert(mantra_now(0, &pass, mask) && pass == 6);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 4, 6, 16, 0, want);
    assert(memcmp(mask, want, GENERATOR_MASK_BYTES) == 0 &&
           "the mask published in pass 5 plays in pass 6");
    assert(!mantra_now(1, &pass, mask));
}

/* A stopped transport plays the first pass at the next start, so that is what plays "now": the pass last heard is not shown, whatever it was, and the preview starts at pass 0. A paused one still stands in its pass. */
static void a_stopped_transport_shows_the_first_pass_and_a_paused_one_the_pass_it_stands_in(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    tell_pass(5u, 0u);
    tell_pass(6u, 0u);
    uint32_t pass = 99;
    uint8_t now[GENERATOR_MASK_BYTES], want[GENERATOR_MASK_BYTES];
    position_result = 0;
    position_step = 3;
    assert(mantra_now(0, &pass, now) && pass == 6 && "playing or paused: the pass heard");
    assert(mantra_position(0) == 3 && "and the step it stands on");
    position_result = DK_E_STATE;
    assert(mantra_position(0) == -1 && "stopped: no position");
    assert(mantra_now(0, &pass, now) && pass == 0 && "stopped: the first pass");
    expected("gravity", 4, 0, 16, 0, want);
    assert(memcmp(now, want, GENERATOR_MASK_BYTES) == 0 &&
           "its mask is the one published for pass 0");
    uint8_t preview[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first = 99, length = 0;
    assert(mantra_preview_masks(0, MANTRA_PREVIEW_MAX, &first, &length, (uint8_t *)preview,
                                GENERATOR_MASK_BYTES) == DK_OK);
    assert(first == 0 && memcmp(preview[0], want, GENERATOR_MASK_BYTES) == 0 &&
           "the preview starts at the first pass");
    expected("gravity", 4, 1, 16, 0, want);
    assert(memcmp(preview[1], want, GENERATOR_MASK_BYTES) == 0 && "and pass 1 follows it");
    position_result = DK_E_BUSY;
    assert(mantra_position(0) == -1 && "no pattern now: no position");
    assert(mantra_now(0, &pass, now) && pass == 6 && "which is not a stop");
    page_result = 3;
    assert(mantra_pattern_page() == 3);
    page_result = DK_E_BUSY;
    assert(mantra_pattern_page() == DK_E_BUSY && "no page is the sequencer's status, not page 0");
}

/* The preview is made by the function that publishes: its masks are the ones the following passes publish, for the settings and length they have. */
static void the_preview_is_what_the_following_passes_publish(void)
{
    reset();
    set_track(0, 1, "spiral", 3);
    load();
    ui_passes(1);
    track_steps = 24;
    tell_pass(9u, 0u);
    tell_pass(10u, 0u);
    uint8_t preview[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first = 0, length = 0;
    assert(mantra_preview_masks(0, MANTRA_PREVIEW_MAX, &first, &length, (uint8_t *)preview,
                                GENERATOR_MASK_BYTES) == DK_OK);
    assert(first == 10 && length == 24);
    /* entry 0 is the pass in force, entry i the pass the event of pass first + i - 1 publishes */
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    assert(mantra_now(0, &pass, now) && pass == 10);
    assert(memcmp(preview[0], now, GENERATOR_MASK_BYTES) == 0);
    assert(mask_pass == first + 1u && memcmp(preview[1], mask_seen, GENERATOR_MASK_BYTES) == 0);
    for (uint32_t i = 2; i < MANTRA_PREVIEW_MAX; ++i) {
        tell_pass(first + i - 1u, 0u);
        assert(mask_pass == first + i);
        assert(memcmp(preview[i], mask_seen, GENERATOR_MASK_BYTES) == 0);
    }
    /* the preview of a track that nothing is heard of starts at pass 0 */
    set_track(3, 1, "gravity", 4);
    ui_passes(1);
    assert(mantra_preview_masks(3, 2, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
               DK_OK &&
           first == 0);
}

static void an_edit_of_a_driven_track_is_published_again_at_once_and_heard_in_the_next_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    tell_pass(5u, 0u); /* publishes pass 6 from density 4 */
    assert(mask_calls == 1 && mask_pass == 6);
    uint8_t want[GENERATOR_MASK_BYTES], old[GENERATOR_MASK_BYTES];
    expected("gravity", 4, 6, 16, 0, old);
    set_track(0, 1, "gravity", 8); /* the page, or the device */
    ui_passes(1);
    assert(mask_calls == 2 && mask_track == 0 && mask_pass == 6 &&
           "the pass already published is replaced");
    expected("gravity", 8, 6, 16, 0, want);
    assert(memcmp(mask_seen, want, GENERATOR_MASK_BYTES) == 0 && memcmp(want, old, 16) != 0);
    ui_passes(3);
    assert(mask_calls == 2 && "nothing changed: nothing is published again");
    /* the preview says what will play: the one in force, then the published one */
    uint8_t preview[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first, length;
    assert(mantra_preview_masks(0, 4, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_OK);
    assert(first == 5 && memcmp(preview[1], want, GENERATOR_MASK_BYTES) == 0);
    uint8_t after[GENERATOR_MASK_BYTES];
    expected("gravity", 8, 7, 16, 0, after);
    assert(memcmp(preview[2], after, GENERATOR_MASK_BYTES) == 0);
    tell_pass(6u, 0u);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    assert(mantra_now(0, &pass, now) && pass == 6 && memcmp(now, want, GENERATOR_MASK_BYTES) == 0 &&
           "the edit is in force in the next pass");
}

static void a_mask_the_service_refuses_is_made_again_in_the_next_sync(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    tell_pass(5u, 0u);
    const uint32_t calls = mask_calls;
    mask_result = DK_E_CONTEXT;
    set_track(0, 1, "gravity", 8);
    ui_passes(2);
    assert(mask_calls == calls && "refused: nothing was taken");
    mask_result = 0;
    ui_passes(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 8, 6, 16, 0, want);
    assert(mask_calls == calls + 1 && mask_pass == 6 && memcmp(mask_seen, want, 16) == 0);
    ui_passes(2);
    assert(mask_calls == calls + 1);
}

static void
an_edit_before_the_first_pass_is_heard_publishes_no_next_mask_and_the_page_shows_all_steps(void)
{
    reset();
    load();
    set_track(0, 1, "gravity", 4);
    ui_passes(1); /* claimed */
    set_track(0, 1, "gravity", 8);
    ui_passes(1);
    assert(mask_calls == 0 && "no pass is heard yet: there is no pass to publish for");
    assert(first_calls == 2 && "the mask of pass 0 follows the edit");
    uint8_t preview[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first, length;
    assert(mantra_preview_masks(0, 3, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_OK);
    uint8_t all[GENERATOR_MASK_BYTES], want[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    assert(first == 0 && memcmp(preview[0], all, 16) == 0 &&
           "before the first pass event the page shows all steps");
    expected("gravity", 8, 1, 16, 0, want);
    assert(memcmp(preview[1], want, 16) == 0);
    tell_pass(40u, 0u);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES];
    assert(
        mantra_now(0, &pass, now) && pass == 40 && memcmp(now, all, 16) == 0 &&
        "the first pass event of a claimed track at pass 40 has no mask for 40: the mask in force stays");
    expected("gravity", 8, 41, 16, 0, want);
    assert(mask_pass == 41 && memcmp(mask_seen, want, 16) == 0);
}

static void
after_a_transport_stop_and_start_pass_0_takes_the_first_mask_and_the_next_pass_its_own(void)
{
    reset();
    set_track(0, 1, "spiral", 3);
    load();
    ui_passes(1);
    tell_pass(20u, 0u);
    tell_pass(21u, 0u); /* in force: the mask published for 21; published: 22 */
    uint8_t in_force[GENERATOR_MASK_BYTES], now[GENERATOR_MASK_BYTES];
    uint32_t pass;
    assert(mantra_now(0, &pass, in_force) && pass == 21);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("spiral", 3, 21, 16, 0, want);
    assert(memcmp(in_force, want, 16) == 0);
    tell_pass(0u, 0u); /* the transport started again: the pass numbers begin at 0 */
    expected("spiral", 3, 0, 16, 0, want);
    assert(mantra_now(0, &pass, now) && pass == 0 && memcmp(now, want, 16) == 0 &&
           memcmp(now, in_force, 16) != 0 &&
           "pass 0 plays the first mask, not the one of the last run");
    assert(mask_pass == 1 && "pass 1 is published from pass 0");
    assert(first_calls == 1 &&
           "the first mask is kept by the service: not published again at a start");
    tell_pass(1u, 0u);
    expected("spiral", 3, 1, 16, 0, want);
    assert(mantra_now(0, &pass, now) && pass == 1 && memcmp(now, want, 16) == 0);
}

static void a_claimed_track_publishes_the_mask_of_pass_0_before_any_pass_and_while_stopped(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 4, 0, 16, 0, want);
    assert(first_calls == 1 && memcmp(first_seen, want, GENERATOR_MASK_BYTES) == 0);
    assert(mask_calls == 0 && "no pass is heard: nothing for pass 1 yet");
    ui_passes(5);
    assert(first_calls == 1 && "settings and length are the same: the service keeps it");
}

static void an_edit_or_a_new_length_while_stopped_replaces_the_mask_of_pass_0(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    uint8_t want[GENERATOR_MASK_BYTES];
    set_track(0, 1, "gravity", 8);
    ui_passes(1);
    expected("gravity", 8, 0, 16, 0, want);
    assert(first_calls == 2 && memcmp(first_seen, want, GENERATOR_MASK_BYTES) == 0);
    track_steps = 12;
    ui_passes(1);
    expected("gravity", 8, 0, 12, 0, want);
    assert(first_calls == 3 && memcmp(first_seen, want, GENERATOR_MASK_BYTES) == 0 &&
           "the pattern got shorter");
    ui_passes(3);
    assert(first_calls == 3);
    /* released and claimed again: the service forgot the mask, so it goes out again */
    set_track(0, 0, "gravity", 8);
    ui_passes(1);
    set_track(0, 1, "gravity", 8);
    ui_passes(1);
    assert(first_calls == 4);
}

static void a_track_with_no_length_now_or_a_refused_mask_is_tried_again_in_the_next_sync(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    track_result = DK_E_BUSY;
    load();
    ui_passes(3);
    assert(owned == 1u && first_calls == 0 && "claimed, but no pattern to measure");
    track_result = 0;
    ui_passes(1);
    assert(first_calls == 1);
    mask_result = DK_E_CONTEXT;
    set_track(0, 1, "gravity", 8);
    ui_passes(2);
    assert(first_calls == 1 && "refused: nothing was taken");
    mask_result = 0;
    ui_passes(1);
    assert(first_calls == 2);
}

static void a_claim_refused_for_another_reason_than_another_owner_is_logged_once(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    claim_result = DK_E_CONTRACT;
    load();
    ui_passes(5);
    assert(owned == 0 && mantra_blocked() == 0 && mantra_driven() == 0 && logs == 1);
}

static void a_claim_refused_for_another_reason_is_logged_once_for_each_track(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    set_track(1, 1, "gravity", 4);
    claim_result = DK_E_CONTRACT;
    load();
    ui_passes(5);
    assert(owned == 0 && logs == 2 && "one line for each track, not one for all");
    /* a track that is switched off and on again is a new refusal */
    set_track(0, 0, "gravity", 4);
    ui_passes(1);
    set_track(0, 1, "gravity", 4);
    ui_passes(3);
    assert(logs == 3);
}

static void the_length_of_a_driven_track_is_the_sequencers_now_and_none_when_it_has_none(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    track_steps = 24;
    assert(mantra_length(0) == 24 && mantra_length(1) == 0 && "track 1 is not driven");
    track_result = DK_E_BUSY;
    assert(mantra_length(0) == 0);
    assert(mantra_length(TRACKS) == 0);
}

static void the_preview_follows_the_settings_and_says_when_there_is_nothing_to_play(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    uint8_t preview[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first, length;
    set_track(0, 1, "gravity", 8);
    assert(mantra_preview_masks(0, 4, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_OK);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 8, 2, 16, 0, want);
    assert(memcmp(preview[2], want, GENERATOR_MASK_BYTES) == 0 && "the settings as they are now");
    set_track(0, 0, "gravity", 8);
    assert(mantra_preview_masks(0, 4, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_E_NOT_FOUND);
    set_track(0, 1, "gravity", 8);
    track_steps = 24;
    set_track(0, 0, "gravity", 8);
    assert(mantra_preview_masks(0, 4, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
               DK_E_NOT_FOUND &&
           length == 24 && "the length is given for a track that is off");
    set_track(0, 1, "gravity", 8);
    track_result = DK_E_BUSY;
    assert(mantra_preview_masks(0, 4, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_E_BUSY);
    track_result = 0;
    assert(mantra_preview_masks(TRACKS, 4, &first, &length, (uint8_t *)preview,
                                GENERATOR_MASK_BYTES) == DK_E_RANGE);
    assert(mantra_preview_masks(0, MANTRA_PREVIEW_MAX + 1, &first, &length, (uint8_t *)preview,
                                GENERATOR_MASK_BYTES) == DK_E_RANGE);
    assert(mantra_preview_masks(0, 0, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_E_RANGE);
}

static void a_track_released_and_claimed_again_starts_over_with_every_step_in_force(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    tell_pass(5u, 0u); /* publishes pass 6 */
    set_track(0, 0, "gravity", 4);
    ui_passes(1);
    assert(mantra_driven() == 0 && releases == 1);
    set_track(0, 1, "gravity", 4);
    ui_passes(1);
    assert(mantra_driven() == 1u && claims == 2);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES], all[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    assert(!mantra_now(0, &pass, now) && memcmp(now, all, 16) == 0 &&
           "no pass heard since the claim");
    tell_pass(6u, 0u); /* the mask published before the release is no longer waiting */
    assert(mantra_now(0, &pass, now) && pass == 6 && memcmp(now, all, 16) == 0);
    assert(mask_pass == 7);
}

static void a_mask_the_service_refused_does_not_come_in_force_in_its_pass(void)
{
    reset();
    set_track(0, 1, "gravity", 4);
    load();
    ui_passes(1);
    mask_result = DK_E_CONTEXT;
    tell_pass(5u, 0u); /* pass 6 is refused */
    mask_result = 0;
    tell_pass(6u, 0u);
    uint32_t pass;
    uint8_t now[GENERATOR_MASK_BYTES], all[GENERATOR_MASK_BYTES];
    memset(all, 0xff, sizeof all);
    assert(mantra_now(0, &pass, now) && pass == 6 && memcmp(now, all, 16) == 0);
    uint8_t preview[MANTRA_PREVIEW_MAX][GENERATOR_MASK_BYTES];
    uint32_t first, length;
    assert(mantra_preview_masks(0, 2, &first, &length, (uint8_t *)preview, GENERATOR_MASK_BYTES) ==
           DK_OK);
    uint8_t want[GENERATOR_MASK_BYTES];
    expected("gravity", 4, 7, 16, 0, want);
    assert(first == 6 && memcmp(preview[1], want, 16) == 0 && "the mask of pass 7, published in 6");
}

int main(void)
{
    a_track_set_on_makes_the_module_claim_it();
    a_track_that_is_off_is_not_claimed_and_a_generator_the_module_lacks_plays_as_programmed();
    the_pass_event_publishes_the_generators_mask_for_the_next_pass();
    the_mask_is_made_for_the_length_the_firmware_gives_each_pass();
    a_device_without_a_track_length_gets_sixteen_steps();
    a_pass_the_service_cannot_measure_now_publishes_nothing_and_asks_again_at_the_next();
    a_length_call_refused_for_good_publishes_nothing_and_is_logged_once();
    a_track_turned_off_is_released_and_one_turned_on_later_is_claimed_whoever_changed_it();
    a_track_another_module_owns_is_reported_and_claimed_when_it_is_free();
    the_pass_and_the_mask_in_force_are_what_the_state_reports();
    the_preview_is_what_the_following_passes_publish();
    a_stopped_transport_shows_the_first_pass_and_a_paused_one_the_pass_it_stands_in();
    an_edit_of_a_driven_track_is_published_again_at_once_and_heard_in_the_next_pass();
    a_mask_the_service_refuses_is_made_again_in_the_next_sync();
    an_edit_before_the_first_pass_is_heard_publishes_no_next_mask_and_the_page_shows_all_steps();
    after_a_transport_stop_and_start_pass_0_takes_the_first_mask_and_the_next_pass_its_own();
    a_claimed_track_publishes_the_mask_of_pass_0_before_any_pass_and_while_stopped();
    an_edit_or_a_new_length_while_stopped_replaces_the_mask_of_pass_0();
    a_track_with_no_length_now_or_a_refused_mask_is_tried_again_in_the_next_sync();
    a_claim_refused_for_another_reason_than_another_owner_is_logged_once();
    a_claim_refused_for_another_reason_is_logged_once_for_each_track();
    the_length_of_a_driven_track_is_the_sequencers_now_and_none_when_it_has_none();
    the_preview_follows_the_settings_and_says_when_there_is_nothing_to_play();
    a_track_released_and_claimed_again_starts_over_with_every_step_in_force();
    a_mask_the_service_refused_does_not_come_in_force_in_its_pass();
    return 0;
}
