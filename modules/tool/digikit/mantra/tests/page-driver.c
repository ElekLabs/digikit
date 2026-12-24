/* Host driver for the device page of digikit/mantra: mantra_page.c with its cells, title and row of steps and the module's own policy (mantra.c, the track settings), over the REAL `dk_focus` glue
 * (page-host/tests/page.rs links the dkrt-focus crate that the system package serves, with a block clock the driver sets) and over fake imports: a fake view pool that keeps the page's callbacks and calls them
 * as the pool does, the fake settings store and sequencer service of the lifecycle driver, and a fake canvas that counts lit pixels. The table of generators is made up (a generator of two parameters and one
 * of four), so the second page is reached. It checks what a user does: open and close, YES, NO, LEFT and RIGHT, a turn that writes the track's setting, the value shown after a turn, a stale revision, a track
 * that changes between frames, no project, a track another module owns, a generator this build lacks, the row of 16 steps (its page, its length, the playhead, stopped and paused), and the keys the page does
 * not use. The knobs have the stock feel: a resting knob swallows its first counts, and how many counts make a step is dkcontrols' to test. Aborts on the first failure. */
#include "fake-settings.h"

#include <dk/shared/keys.h>

#include "../src/c/generators.h"
#include "../src/c/mantra.h"
#include "../src/c/mantra_page.h"
#include "../src/c/name_hash.h"
#include "../src/c/track_settings.h"
#include "../src/c/track_value.h"

#define TRACKS 16u

#include "fake-sequencer.h"

#include "fake-canvas.h"
#include "fake-input.h"

/* ---- the made-up generators: "duo" plays every fourth step, "quad" every other step from the pass's parity ---- */
static const char *const shapes[] = {"Plain", "Wide"};
static const char *const letters[] = {"X", "Y", "Z"};
static const dk_generator_param duo_params[2] = {
    {"density", "Density", DK_GENERATOR_LENGTH_VALUE, 0, 128, 4, 0, 0},
    {"shape", "Shape", DK_GENERATOR_CHOICE, 0, 1, 0, 2, shapes},
};
static const dk_generator_param quad_params[4] = {
    {"a", "Aa", DK_GENERATOR_VALUE, 0, 9, 1, 0, 0},
    {"b", "Bb", DK_GENERATOR_VALUE, 0, 9, 2, 0, 0},
    {"c", "Cc", DK_GENERATOR_CHOICE, 0, 2, 0, 3, letters},
    {"d", "Dd", DK_GENERATOR_VALUE, 0, 9, 5, 0, 0},
};

static void duo_run(const int32_t values[4], const dk_generator_inputs *in, uint8_t mask[16])
{
    (void)values;
    for (uint32_t s = 0; s < in->length; s += 4)
        mask[s >> 3] = (uint8_t)(mask[s >> 3] | (1u << (s & 7)));
}

static void quad_run(const int32_t values[4], const dk_generator_inputs *in, uint8_t mask[16])
{
    (void)values;
    for (uint32_t s = 0; s < in->length; ++s)
        if (s % 2u == in->pass % 2u)
            mask[s >> 3] = (uint8_t)(mask[s >> 3] | (1u << (s & 7)));
}

const dk_generator_info dk_generators[] = {
    {"duo", "Duo", "Two parameters", 2, duo_params, duo_run},
    {"quad", "Quad", "Four parameters", 4, quad_params, quad_run},
};
const uint32_t dk_generators_count = 2;

static const uint32_t knob_frame[17] = {1};
const dk_glyph dk_glyph_widget_knob = {.w = 17, .h = 17, .frame_count = 1, .frames = knob_frame};
const dk_glyph dk_glyph_widget_switch = {.w = 17, .h = 17, .frame_count = 1, .frames = knob_frame};

/* ---- the fake view pool: the callbacks of the open view, which the driver calls as the pool does ---- */
/* page.rs: the block clock the focus reads (1500 a second). */
void test_set_now(uint32_t blocks);

static int selected_track;
static dk_ui_view_desc view_desc;
static fake_input_fn *view_input;
static int view_is_open;
static uint32_t view_opens, view_toggles;
static int view_token;

dk_ui_view *dk_ui_view_open(dk_ui *ui, const dk_ui_view_desc *desc)
{
    (void)ui;
    assert(desc->size == sizeof *desc && desc->id && desc->draw);
    view_desc = *desc;
    view_input = desc->input;
    view_is_open = 1;
    ++view_opens;
    return (dk_ui_view *)&view_token;
}
/* Closing, toggling and the default of NO are the pool's, proved in runtime/platform/ui/host/tests/views.rs; the fake records the toggle and opens. */
dk_ui_view *dk_ui_view_toggle(dk_ui *ui, const dk_ui_view_desc *desc)
{
    ++view_toggles;
    return dk_ui_view_open(ui, desc);
}
int32_t dk_selected_track(void)
{
    return selected_track;
}

static fake_canvas canvas;
static dk_ui *const ui_token = (dk_ui *)&view_token;

static void begin(void)
{
    test_set_now(0);
    fake_settings_reset();
    fake_settings_after_get = 0;
    track_settings_init(&fake_settings, TRACKS);
    track_result = 0;
    track_steps = 16;
    length_asked = 0;
    position_result = 0;
    position_step = 0;
    page_result = 0;
    logs = 0;
    freeze_calls = 0;
    freeze_result = 0;
    freeze_probe = 0;
    owned = claims = releases = mask_calls = first_calls = 0;
    owner_other = 0;
    claim_result = 0;
    mask_result = 0;
    pass_fn = 0;
    selected_track = 0;
    view_is_open = 0;
    view_opens = view_toggles = 0;
    assert(mantra_start((dk_module_ctx *)1) == DK_OK);
    mantra_page_init(ui_token);
    mantra_page_open(0, 0);
    assert(view_is_open && view_desc.draw && view_input && "the page opens with its input");
}

static void frame(void)
{
    fake_canvas_clear(&canvas);
    view_desc.draw(view_desc.arg, &canvas.base);
}

static int32_t key(uint32_t code, uint32_t pressed)
{
    return fake_input_key(view_input, view_desc.arg, code, pressed);
}

static void turn(uint32_t encoder, int32_t delta, uint32_t coarse)
{
    assert(fake_input_turn(view_input, view_desc.arg, encoder, delta, coarse) == 1 &&
           "a turn is always used");
    mantra_sync();
}

static void turn_func(uint32_t encoder, int32_t delta, uint32_t coarse)
{
    assert(fake_input_turn_func(view_input, view_desc.arg, encoder, delta, coarse) == 1 &&
           "a turn is always used");
    mantra_sync();
}

/* One event of 8 counts on a resting knob: the stock bucket swallows it whole, and the knob's next event steps. */
static void wake(uint32_t encoder, int32_t direction)
{
    turn(encoder, 8 * direction, 0);
}

/* Single counts until the store is written: one step of the cell. */
static void nudge(uint32_t encoder, int32_t direction)
{
    const uint32_t puts = fake_settings.puts;
    for (uint32_t n = 0; n < 40u && fake_settings.puts == puts; ++n)
        turn(encoder, direction, 0);
    assert(fake_settings.puts != puts && "the knob stepped");
}

/* 22 single counts: at most one step of a stepped cell whatever the knob did before (up to 16 counts of the lockout, then 6 for the step), for a turn that may store nothing. */
static void click_func(uint32_t encoder, int32_t direction, uint32_t func)
{
    for (uint32_t n = 0; n < 22u; ++n) {
        if (func)
            turn_func(encoder, direction, 0);
        else
            turn(encoder, direction, 0);
    }
}
static void click(uint32_t encoder, int32_t direction)
{
    click_func(encoder, direction, 0);
}

/* A long pushed turn: two events, as the first may be swallowed. */
static void spin(uint32_t encoder, int32_t direction)
{
    turn(encoder, 200 * direction, 1);
    turn(encoder, 200 * direction, 1);
}

static track_setting stored(uint32_t track)
{
    track_setting s;
    track_settings_read(track, &s);
    return s;
}

static void set_on(uint32_t track, uint32_t on, const char *generator)
{
    track_set_result r;
    assert(track_settings_set(track, on, generators_find_name(generator), 0, 0,
                              track_settings_track_revision(track), &r) == DK_OK);
}

/* The row of steps, in the pixels of the layout: group g starts at x 22 + 26g, a step is a box 5 wide and 8 high, 6 apart, the row's top is y 46; the playhead is a bar under its box, at y 55. */
enum { STEPS_TOP = 40, ROW_Y = 46, BOX_W = 5, BOX_H = 8, BAR_Y = 55 };
static int32_t box_x(uint32_t at)
{
    return 22 + (int32_t)(at / 4u) * 26 + (int32_t)(at % 4u) * 6;
}
/* 2 when the box of the step is filled, 1 when it is an outline, 0 when it is not drawn. */
static int box_kind(uint32_t at)
{
    const int32_t x = box_x(at);
    uint32_t lit = 0;
    for (int32_t dy = 0; dy < BOX_H; ++dy)
        for (int32_t dx = 0; dx < BOX_W; ++dx)
            lit += canvas.px[ROW_Y + dy][x + dx];
    return lit == BOX_W * BOX_H ? 2 : lit == 2u * BOX_W + 2u * (BOX_H - 2u) ? 1 : lit ? -1 : 0;
}
static int bar_under(uint32_t at)
{
    return canvas.px[BAR_Y][box_x(at)] && canvas.px[BAR_Y][box_x(at) + BOX_W - 1];
}
static uint32_t bars(void)
{
    uint32_t n = 0;
    for (uint32_t x = 0; x < FAKE_W; ++x)
        n += canvas.px[BAR_Y][x];
    return n;
}
static uint32_t boxes_drawn(void)
{
    uint32_t n = 0;
    for (uint32_t at = 0; at < 16; ++at)
        n += box_kind(at) != 0;
    return n;
}
static uint32_t filled_boxes(void)
{
    uint32_t n = 0;
    for (uint32_t at = 0; at < 16; ++at)
        n += box_kind(at) == 2;
    return n;
}

static void the_shortcut_toggles_the_page(void)
{
    begin();
    assert(view_toggles == 1 && "the shortcut opens it by toggle");
    mantra_page_open(0, 0);
    assert(view_toggles == 2 && "and each press toggles again");
}

static void the_page_shows_the_selected_track(void)
{
    begin();
    selected_track = 2;
    frame();
    assert(fake_has_text(&canvas, "T3 DUO") && fake_has_text(&canvas, "On") &&
           fake_has_text(&canvas, "Gen") && fake_has_text(&canvas, "Dens") &&
           fake_has_text(&canvas, "Shap"));
    assert(canvas.glyph_count == 4 && "four cells: ON, the generator and its two parameters");
    assert(filled_boxes() == 16 && "a track that is off plays every step");
    selected_track = 5;
    frame();
    assert(fake_has_text(&canvas, "T6 DUO") && "the track is read in each frame");
}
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
    assert(stored(0).generator == &dk_generators[0] && "the generator stays");
    frame();
    assert(fake_has_text(&canvas, "OFF"));
    assert(key(DK_KEY_YES, 1) == 0 && key(DK_KEY_YES, 0) == 0 && !stored(0).on &&
           "YES is not used: one way to do it");
}
static void the_value_of_a_turned_cell_gives_way_to_its_label(void)
{
    begin();
    nudge(2, 1);
    frame();
    assert(fake_has_text(&canvas, "5") && !fake_has_text(&canvas, "Dens"));
    test_set_now(5u * 1500u);
    frame();
    assert(fake_has_text(&canvas, "Dens") && !fake_has_text(&canvas, "5") &&
           "5 s after the turn the label is back, with no event");
}

static uint32_t probe_on_at_freeze;
static uint32_t probe_owned_at_freeze;
static void probe_the_settings(void)
{
    probe_on_at_freeze = stored(2).on;
    probe_owned_at_freeze = owned;
}

/* FUNC held with ON turned left: the track is turned off first, then the sequencer mutes the rested trigs while mantra still drives the track; the next tick releases it. */
static void func_with_on_turned_left_switches_off_then_freezes(void)
{
    begin();
    selected_track = 2;
    nudge(0, 1);
    assert(stored(2).on && owned == 4u && freeze_calls == 0);
    probe_on_at_freeze = 1;
    freeze_probe = probe_the_settings;
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && freeze_track == 2u && "the Freeze of the selected track");
    assert(probe_on_at_freeze == 0 && probe_owned_at_freeze == 4u &&
           "off was written before the call, and the track was still driven during it");
    assert(!stored(2).on && owned == 0 && "then released");
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && "already off: nothing to freeze, no second call");
}

static void a_refused_mute_leaves_the_track_off(void)
{
    begin();
    nudge(0, 1);
    freeze_result = DK_E_BUSY;
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && "asked");
    assert(!stored(0).on && owned == 0 && "refused: off, as ON turned left without FUNC");
    freeze_result = 0;
    click_func(0, -1, 1);
    assert(freeze_calls == 1u && "the track is off now: the same turn does nothing");
}

static void a_failed_store_mutes_nothing(void)
{
    begin();
    nudge(0, 1);
    fake_settings_put_result = DK_E_BUSY;
    click_func(0, -1, 1);
    assert(freeze_calls == 0 && "the store failed: no Freeze call");
    fake_settings_put_result = 0;
    assert(stored(0).on && owned == 1u && "and mantra stays on");
}

static void without_func_or_on_another_cell_there_is_no_freeze(void)
{
    begin();
    nudge(0, 1);
    nudge(0, -1);
    assert(!stored(0).on && freeze_calls == 0 && "ON left without FUNC only switches off");
    nudge(0, 1);
    click_func(2, 1, 1);
    click_func(1, 1, 1);
    click_func(0, 1, 1);
    assert(freeze_calls == 0 && stored(0).on && "FUNC with another cell or direction");
}

static void a_track_mantra_does_not_drive_is_not_frozen(void)
{
    begin();
    owner_other = 1;
    nudge(0, 1);
    assert(stored(0).on && !owned && "on, but another module owns the track");
    click_func(0, -1, 1);
    assert(freeze_calls == 0 && !stored(0).on && "a plain off: no call");
}

static void no_is_not_used(void)
{
    begin();
    assert(key(DK_KEY_NO, 1) == 0 && key(DK_KEY_NO, 0) == 0 &&
           "NO is the pool's: the page leaves it");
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

/* A turn of the later cell stores that one value only: the earlier ones stay unstored, so a later change of their defaults still reaches the track. */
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

static void a_turn_on_a_track_that_is_on_publishes_at_once(void)
{
    begin();
    nudge(0, 1);
    const uint32_t first = first_calls;
    nudge(2, 1);
    assert(stored(0).on && stored(0).values[0] == 5);
    assert(first_calls > first && "the first pass is published again with the new settings");
}

static void knob_b_steps_through_the_generators_and_keeps_each_ones_values(void)
{
    begin();
    for (uint32_t n = 0; n < 5u; ++n)
        nudge(2, 1);
    assert(stored(0).values[0] == 9);
    nudge(1, 1);
    assert(stored(0).generator == &dk_generators[1] && stored(0).values[0] == 1 &&
           "quad shows its own default a");
    for (uint32_t n = 0; n < 3u; ++n)
        nudge(2, 1);
    assert(stored(0).values[0] == 4);
    click(1, 1);
    assert(stored(0).generator == &dk_generators[1] && "the last generator is the end");
    nudge(1, -1);
    assert(stored(0).generator == &dk_generators[0] && stored(0).values[0] == 9 &&
           "duo has the density it was given");
    nudge(1, 1);
    assert(stored(0).values[0] == 4 && "and quad its a");
    frame();
    assert(fake_has_text(&canvas, "QUAD") && !fake_has_text(&canvas, "Quad"));
}

static uint32_t dots_lit(void)
{
    uint32_t dots = 0;
    for (uint32_t y = 8; y < FAKE_H; ++y) /* below the title strip */
        for (uint32_t x = 125; x < 128; ++x)
            dots += canvas.px[y][x];
    return dots;
}

static void parameters_three_and_four_are_on_a_second_page(void)
{
    begin();
    assert(key(DK_KEY_RIGHT, 1) == 0 && key(DK_KEY_LEFT, 1) == 0 &&
           "a generator of two parameters has no second page: the keys are not used");
    frame();
    assert(dots_lit() == 0 && "no page dots");
    nudge(1, 1);
    assert(key(DK_KEY_LEFT, 1) == 1 && key(DK_KEY_LEFT, 0) == 1 && "the first page is the end");
    frame();
    assert(fake_has_text(&canvas, "Aa") && fake_has_text(&canvas, "Bb") &&
           "LEFT on the first page stays on it");
    assert(key(DK_KEY_RIGHT, 1) == 1 && key(DK_KEY_RIGHT, 0) == 1);
    frame();
    assert(fake_has_text(&canvas, "Cc") && fake_has_text(&canvas, "Dd") &&
           !fake_has_text(&canvas, "Aa") && !fake_has_text(&canvas, "Gen") &&
           !fake_has_text(&canvas, "On") && "nothing of the first page is repeated");
    assert(dots_lit() > 0 && "the page dots, at the right edge");
    assert(canvas.glyph_count == 2 && "two cells: the third and fourth parameter");
    nudge(1, 1);
    assert(stored(0).values[3] == 6 && stored(0).values[0] == 1 &&
           "B is the fourth parameter on the second page");
    nudge(0, 1);
    assert(stored(0).values[2] == 1 && "A is the third");
    spin(2, 1);
    assert(stored(0).values[3] == 6 && stored(0).values[1] == 2 && "C is empty");
    assert(key(DK_KEY_RIGHT, 1) == 1 && "the last page is the end");
    frame();
    assert(fake_has_text(&canvas, "Dd"));
    assert(key(DK_KEY_LEFT, 1) == 1);
    frame();
    assert(fake_has_text(&canvas, "Aa") && "LEFT moves back");
    nudge(1, -1);
    assert(key(DK_KEY_RIGHT, 1) == 0 && "and a generator with one page is back where it was");
}

static void the_knobs_are_where_the_stock_parameter_page_has_them(void)
{
    begin();
    nudge(0, 1);
    frame();
    assert(canvas.glyph_count == 4);
    for (uint32_t c = 0; c < 4; ++c)
        assert(canvas.glyph_x[c] == 25 + 26 * (int32_t)c && canvas.glyph_y[c] == 13 &&
               "knob box c: x 24 + 26c, top row 13");
}

/* Another writer (the Workbench page) sets density 10 between the page's read of the revision and its read of the setting. */
static void rival_writes_density_ten(void)
{
    const int32_t ten[1] = {10};
    track_set_result r;
    assert(track_settings_set(0, 0, &dk_generators[0], ten, 1, track_settings_track_revision(0),
                              &r) == DK_OK);
}

/* The same writer, on a track that is on: it stays on. */
static void rival_writes_density_ten_staying_on(void)
{
    const int32_t ten[1] = {10};
    track_set_result r;
    assert(track_settings_set(0, 1, &dk_generators[0], ten, 1, track_settings_track_revision(0),
                              &r) == DK_OK);
}

static void a_freeze_from_older_settings_writes_and_mutes_nothing(void)
{
    begin();
    set_on(0, 1, "duo");
    mantra_sync();
    assert(stored(0).on && owned == 1u);
    wake(0, -1);
    fake_settings_after_get = rival_writes_density_ten_staying_on;
    const uint32_t puts_before = fake_settings.puts;
    turn_func(0, -6, 0);
    assert(freeze_calls == 0 && "a stale revision: no Freeze call");
    assert(stored(0).on && owned == 1u && fake_settings.puts == puts_before + 1u &&
           "only the other writer wrote, and mantra stays on");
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

static void a_track_another_module_owns_says_so_and_can_be_edited(void)
{
    begin();
    owner_other = 1;
    nudge(0, 1);
    assert(mantra_blocked() == 1u);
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
    assert(stored(0).generator == &dk_generators[0] && "B chooses the first generator");
}

static void the_row_is_the_steps_the_trig_keys_show(void)
{
    begin();
    nudge(0, 1);
    frame();
    /* nothing is playing: the first pass, what the next PLAY plays: every fourth step */
    position_result = DK_E_STATE;
    frame();
    assert(boxes_drawn() == 16 && filled_boxes() == 4 && box_kind(0) == 2 && box_kind(4) == 2 &&
           box_kind(1) == 1 && "16 steps, in four groups of four under the four knobs");
    assert(bars() == 0 && "no playhead while stopped");
    track_steps = 64;
    page_result = 2;
    mantra_sync();
    frame();
    assert(boxes_drawn() == 16 && "the row is one page of 16, whatever the length");
    track_steps = 40;
    page_result = 2;
    frame();
    assert(boxes_drawn() == 8 && "page 2 of a 40-step track: the 8 steps it has");
    page_result = 3;
    frame();
    assert(boxes_drawn() == 0 && "a page past the end of the track");
    page_result = 0;
    track_steps = 12;
    frame();
    assert(boxes_drawn() == 12 && box_kind(11) != 0 && box_kind(12) == 0 &&
           "a 12-step track draws 12");
    page_result = -5;
    frame();
    assert(boxes_drawn() == 0 && "no page from the sequencer: no row, not a guessed page");
    page_result = 0;
    track_result = DK_E_BUSY;
    frame();
    assert(boxes_drawn() == 0 && "no length: no row");
}

static void the_playhead_is_a_bar_under_its_box_when_it_is_on_the_page(void)
{
    begin();
    set_on(0, 1, "quad");
    mantra_sync();
    track_steps = 32;
    position_result = 0;
    position_step = 5;
    page_result = 0;
    frame();
    assert(bar_under(5) && bars() == BOX_W && "one bar, as wide as its box");
    position_step = 21;
    frame();
    assert(bars() == 0 && "step 21 is on page 1");
    page_result = 1;
    frame();
    assert(bar_under(5) && "step 21 is the sixth box of page 1");
    position_step = 5;
    position_result = DK_E_STATE;
    frame();
    assert(bars() == 0 && "stopped: no playhead");
}

static void a_playing_step_and_a_resting_one_stay_apart_under_the_playhead(void)
{
    begin();
    set_on(0, 1, "quad");
    mantra_sync();
    pass_fn(pass_arg, 0u << 4 | 0u);
    pass_fn(pass_arg, 1u << 4 | 0u);
    uint32_t pass;
    uint8_t mask[GENERATOR_MASK_BYTES];
    assert(mantra_now(0, &pass, mask) == 1);
    position_result = 0;
    for (uint32_t step = 0; step < 2; ++step) {
        position_step = step;
        frame();
        const int played = (mask[step >> 3] >> (step & 7)) & 1;
        assert(bar_under(step) && box_kind(step) == (played ? 2 : 1) &&
               "the bar does not change the box: filled when it plays, an outline when it rests");
    }
    assert(filled_boxes() == 8 && "quad plays every other step");
}

static void
once_a_pass_is_heard_the_page_shows_the_mask_in_force_and_after_a_stop_the_first_pass(void)
{
    begin();
    set_on(0, 1, "quad");
    mantra_sync();
    pass_fn(pass_arg, 0u << 4 | 0u);
    uint32_t pass;
    uint8_t mask[GENERATOR_MASK_BYTES];
    assert(mantra_now(0, &pass, mask) == 1 && pass == 0);
    uint32_t played = 0;
    for (uint32_t s = 0; s < 16; ++s)
        played += (mask[s >> 3] >> (s & 7)) & 1u;
    frame();
    assert(filled_boxes() == played);
    pass_fn(pass_arg, 1u << 4 | 0u);
    pass_fn(pass_arg, 2u << 4 | 0u);
    assert(mantra_now(0, &pass, mask) == 1 && pass == 2);
    position_result = DK_E_STATE;
    uint8_t first[GENERATOR_MASK_BYTES];
    assert(mantra_now(0, &pass, first) == 1 && pass == 0 && "stopped: the first pass again");
    generators_mask(&dk_generators[1], stored(0).values, 0, 16, 0, mask);
    assert(memcmp(first, mask, GENERATOR_MASK_BYTES) == 0);
}

static void a_key_the_page_does_not_use_goes_on(void)
{
    begin();
    const uint32_t unused[] = {DK_KEY_PLAY, DK_KEY_STOP, DK_KEY_RECORD, DK_KEY_TRK,
                               DK_KEY_FUNC, DK_KEY_UP,   DK_KEY_TRIG1,  DK_KEY_TRIG16,
                               DK_KEY_ENC1, DK_KEY_PAGE, DK_KEY_YES};
    for (uint32_t i = 0; i < sizeof unused / sizeof unused[0]; ++i) {
        assert(key(unused[i], 1) == 0 && "the press is not used");
        assert(key(unused[i], 0) == 0 && "nor the release");
    }
    assert(view_is_open && fake_settings.puts == 0);
}

int mantra_page_c_run(void)
{
    the_shortcut_toggles_the_page();
    the_page_shows_the_selected_track();
    the_on_cell_switches_the_track_on_and_off_and_yes_is_not_used();
    the_value_of_a_turned_cell_gives_way_to_its_label();
    func_with_on_turned_left_switches_off_then_freezes();
    a_refused_mute_leaves_the_track_off();
    a_failed_store_mutes_nothing();
    without_func_or_on_another_cell_there_is_no_freeze();
    a_track_mantra_does_not_drive_is_not_frozen();
    no_is_not_used();
    a_turn_writes_the_setting_of_a_track_that_is_off();
    a_turn_stores_only_the_turned_value();
    a_turn_on_a_track_that_is_on_publishes_at_once();
    knob_b_steps_through_the_generators_and_keeps_each_ones_values();
    parameters_three_and_four_are_on_a_second_page();
    a_freeze_from_older_settings_writes_and_mutes_nothing();
    a_stale_revision_writes_nothing();
    the_track_can_change_between_frames();
    with_no_project_nothing_is_edited();
    a_track_another_module_owns_says_so_and_can_be_edited();
    a_generator_this_build_lacks_says_so_and_a_turn_chooses_one();
    the_knobs_are_where_the_stock_parameter_page_has_them();
    the_row_is_the_steps_the_trig_keys_show();
    the_playhead_is_a_bar_under_its_box_when_it_is_on_the_page();
    a_playing_step_and_a_resting_one_stay_apart_under_the_playhead();
    once_a_pass_is_heard_the_page_shows_the_mask_in_force_and_after_a_stop_the_first_pass();
    a_key_the_page_does_not_use_goes_on();
    return 0;
}
