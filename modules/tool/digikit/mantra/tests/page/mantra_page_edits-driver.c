/* Host test of the device page: what a turn stores. */
#undef NDEBUG
#include "fakes/fake-page.h"

#include "generator/name_hash.h"
#include "settings/track_value.h"

static void the_on_cell_switches_the_track_on_and_off_and_yes_is_not_used(void)
{
    begin();
    nudge(0, 1);
    assert(stored(0).on && stored(0).generator && owned == 1u && "on: stored, claimed");
    frame();
    assert(fake_has_text(&canvas, "ON") && "the cell shows its value when turned");
    spin(0, 1);
    assert(stored(0).on && claims == 1u && "more to the right does nothing");
    nudge(0, -1);
    assert(!stored(0).on && owned == 0 && releases == 1u && "off: stored, released");
    assert(stored(0).generator == script_store_at(0) && "the generator stays");
    frame();
    assert(fake_has_text(&canvas, "OFF"));
    assert(key(DK_KEY_YES, 1) == 0 && key(DK_KEY_YES, 0) == 0 && !stored(0).on &&
           "YES is not used: one way to do it");
}

static void a_turn_writes_the_setting_of_a_track_that_is_off(void)
{
    begin();
    selected_track = 3;
    nudge(2, 1);
    assert(stored(3).values[0] == 5 && !stored(3).on && "density 4 to 5; still off");
    spin(2, -1);
    assert(stored(3).values[0] == 0 && "a long coarse turn clamps at 0");
    nudge(3, 1);
    assert(stored(3).values[1] == 1 && "the choice");
    frame();
    assert(
        fake_has_text(&canvas, "WIDE") && !fake_has_text(&canvas, "Wide") &&
        "the cell turned last shows its value in capitals, as the stock cells do (no descender runs out of the cell)");
    assert(stored(0).values[0] == 4 && "another track is as it was");
    const uint32_t puts = fake_settings.puts;
    click(3, 1);
    assert(fake_settings.puts == puts && "at the end of the range nothing is written");
    spin(7, 1);
    assert(fake_settings.puts == puts && "an encoder with no cell");
}

/* Only the turned value is stored. A new default of the others still reaches the track. */
static void a_turn_stores_only_the_turned_value(void)
{
    begin();
    nudge(3, 1);
    uint8_t v[TRACK_VALUE_MAX];
    const int32_t n = dk_settings_get(&fake_settings, "t0", v, sizeof v);
    int32_t got;
    assert(n > 0 && track_value_param(v, (uint32_t)n, name_hash("duo"), name_hash("shape"), &got));
    assert(!track_value_param(v, (uint32_t)n, name_hash("duo"), name_hash("density"), &got) &&
           "the density was not turned: it is not stored");
}

static void a_turn_on_a_track_that_is_on_sends_steps_at_once(void)
{
    begin();
    nudge(0, 1);
    const uint32_t first = first_calls;
    nudge(2, 1);
    assert(stored(0).on && stored(0).values[0] == 5);
    assert(first_calls > first && "the first pass is sent again with the new settings");
}

static void knob_b_steps_through_the_generators_and_keeps_each_ones_values(void)
{
    begin();
    for (uint32_t n = 0; n < 5u; ++n)
        nudge(2, 1);
    assert(stored(0).values[0] == 9);
    nudge(1, 1);
    assert(stored(0).generator == script_store_at(1) && stored(0).values[0] == 1 &&
           "quad shows its own default a");
    for (uint32_t n = 0; n < 3u; ++n)
        nudge(2, 1);
    assert(stored(0).values[0] == 4);
    click(1, 1);
    assert(stored(0).generator == script_store_at(1) && "the last generator is the end");
    nudge(1, -1);
    assert(stored(0).generator == script_store_at(0) && stored(0).values[0] == 9 &&
           "duo has the density it was given");
    nudge(1, 1);
    assert(stored(0).values[0] == 4 && "and quad its a");
    frame();
    assert(fake_has_text(&canvas, "QUAD") && !fake_has_text(&canvas, "Quad"));
}

/* The Workbench page writes density 10 between the revision read and the setting read. */
static void rival_writes_density_ten(void)
{
    const int32_t ten[1] = {10};
    track_set_result r;
    assert(track_settings_set(0, 0, script_store_at(0), ten, 1, track_settings_track_revision(0),
                              &r) == DK_OK);
}

static void a_stale_revision_writes_nothing(void)
{
    begin();
    set_on(0, 0, "duo");
    wake(2, 1);
    fake_settings_after_get = rival_writes_density_ten;
    const uint32_t puts_before = fake_settings.puts;
    turn(2, 3, 0);
    assert(stored(0).values[0] == 10 && fake_settings.puts == puts_before + 1u &&
           "only the other writer wrote: the turn was made from older settings");
    nudge(2, 1);
    assert(stored(0).values[0] == 11 && "the next turn is made from what the store holds");
}

static void a_track_another_module_owns_says_so_and_can_be_edited(void)
{
    begin();
    owner_other = 1;
    nudge(0, 1);
    assert(mantra_taken_tracks() == 1u);
    frame();
    assert(fake_has_text(&canvas, "T1 DUO TAKEN"));
    nudge(2, 1);
    assert(stored(0).values[0] == 5 && stored(0).on);
}

static void a_generator_this_build_lacks_says_so_and_a_turn_chooses_one(void)
{
    begin();
    const uint8_t gone[6] = {1, 1, 0xde, 0xad, 0xbe, 0xef};
    fake_settings_plant("t0", gone, sizeof gone);
    frame();
    assert(fake_has_text(&canvas, "T1 NO GENERATOR"));
    spin(2, 1);
    assert(stored(0).generator == 0 && "no parameter to turn");
    nudge(0, -1);
    assert(!stored(0).on && stored(0).gone &&
           "ON still switches it off and keeps the stored generator");
    nudge(1, -1);
    assert(stored(0).generator == script_store_at(0) && "B chooses the first generator");
}

static void the_track_can_change_between_frames(void)
{
    begin();
    selected_track = 1;
    frame();
    assert(fake_has_text(&canvas, "T2 DUO"));
    selected_track = 3;
    nudge(2, 1);
    assert(stored(3).values[0] == 5 && stored(1).values[0] == 4 &&
           "the turn is for the track selected now");
    frame();
    assert(fake_has_text(&canvas, "T4 DUO"));
}

static void with_no_project_nothing_is_edited(void)
{
    begin();
    selected_track = -2;
    frame();
    assert(fake_has_text(&canvas, "NO TRACK") && canvas.glyph_count == 0);
    assert(fake_lit_from(&canvas, STEPS_TOP) == 0);
    const uint32_t puts = fake_settings.puts;
    spin(0, 1);
    spin(1, 1);
    spin(2, 1);
    assert(fake_settings.puts == puts && "nothing written");
    selected_track = 20;
    frame();
    assert(fake_has_text(&canvas, "NO TRACK") && "a track the device lacks");
    assert(key(DK_KEY_NO, 1) == 0 && "NO is still left to the pool");
}

int main(void)
{
    the_on_cell_switches_the_track_on_and_off_and_yes_is_not_used();
    a_turn_writes_the_setting_of_a_track_that_is_off();
    a_turn_stores_only_the_turned_value();
    a_turn_on_a_track_that_is_on_sends_steps_at_once();
    knob_b_steps_through_the_generators_and_keeps_each_ones_values();
    a_stale_revision_writes_nothing();
    a_track_another_module_owns_says_so_and_can_be_edited();
    a_generator_this_build_lacks_says_so_and_a_turn_chooses_one();
    the_track_can_change_between_frames();
    with_no_project_nothing_is_edited();
    return 0;
}
