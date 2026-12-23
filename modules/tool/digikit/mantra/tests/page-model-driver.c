/* Host driver for page_model.c of digikit/mantra: the knob cells of a track's setting over a generator table, and what a turn stores. Pure: no settings, no SDK call. The table is the module's own (spiral, gravity)
 * and a made-up generator with four parameters, to reach the second page. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include "../src/c/page_model.h"

static const char *const maps[] = {"Four on the floor", "Offbeat-led", "Broken"};
static const dk_generator_param four_params[4] = {
    {"a", "Alpha", DK_GENERATOR_VALUE, 0, 9, 1, 0, 0},
    {"b", "Beta", DK_GENERATOR_VALUE, -5, 5, 0, 0, 0},
    {"c", "Gamma", DK_GENERATOR_CHOICE, 0, 2, 0, 3, maps},
    {"d", "Delta", DK_GENERATOR_LENGTH_VALUE, 0, 128, 4, 0, 0},
};
/* The module's generators, then the made-up one. */
static dk_generator_info table[3];

static void build_table(void)
{
    const dk_generator_info *real_spiral = generators_find_name("spiral");
    const dk_generator_info *real_gravity = generators_find_name("gravity");
    assert(real_spiral && real_gravity);
    table[0] = *real_spiral;
    table[1] = *real_gravity;
    table[2] = (dk_generator_info){"quad", "Quad", "", 4, four_params, 0};
}

static track_setting setting_of(uint32_t index, uint32_t on, int32_t a, int32_t b, int32_t c,
                                int32_t d)
{
    track_setting s = {.on = on, .generator = &table[index], .values = {a, b, c, d}};
    return s;
}

static page_input input_for(const track_setting *s, uint32_t length, uint32_t page)
{
    return (page_input){.generators = table,
                        .generator_count = 3,
                        .track = 2,
                        .setting = s,
                        .length = length,
                        .page = page,
                        .position = PAGE_NO_PLAYHEAD};
}

static int same(const char *a, const char *b)
{
    return strcmp(a, b) == 0;
}

static void spiral_cells(void)
{
    track_setting s = setting_of(0, 1, 6, 3, 0, 0);
    page_input in = input_for(&s, 12, 0);
    page_model m;
    page_model_make(&m, &in);
    assert(m.state == PAGE_EDIT && m.pages == 1 && m.page == 0 && m.step_count == 12);
    assert(same(m.title, "T3 SPIRAL") && "the ON cell shows on and off, the title does not");
    assert(m.cells[0].used && m.cells[0].toggle && same(m.cells[0].label, "On") &&
           same(m.cells[0].text, "ON") && m.cells[0].value == 1 && m.cells[0].max == 1);
    assert(m.cells[1].used && !m.cells[1].toggle && same(m.cells[1].label, "Gen") &&
           same(m.cells[1].text, "Spiral"));
    assert(m.cells[1].value == 0 && m.cells[1].min == 0 && m.cells[1].max == 2);
    assert(m.cells[2].used && same(m.cells[2].label, "Density") && same(m.cells[2].text, "6"));
    assert(m.cells[2].value == 6 && m.cells[2].min == 0 && m.cells[2].max == 12);
    assert(m.cells[3].used && same(m.cells[3].label, "Offset") && same(m.cells[3].text, "3"));
    assert(m.cells[3].max == 127 && "ON, the generator and both parameters fill the four cells");
    s.on = 0;
    page_model_make(&m, &in);
    assert(m.cells[0].value == 0 && same(m.cells[0].text, "OFF") && same(m.title, "T3 SPIRAL"));
}

static void length_ends_a_length_parameter(void)
{
    track_setting s = setting_of(0, 0, 100, 0, 0, 0);
    page_input in = input_for(&s, 0, 0);
    page_model m;
    page_model_make(&m, &in);
    assert(same(m.title, "T3 SPIRAL"));
    assert(m.step_count == 0 && m.playhead == PAGE_NO_PLAYHEAD &&
           "an unknown length (busy, a pattern change) draws no step row");
    assert(m.cells[2].max == 128 && m.cells[2].value == 100 &&
           "with no length the declared range holds");
    in.length = 64;
    page_model_make(&m, &in);
    assert(m.cells[2].max == 64 && m.cells[2].value == 64 && same(m.cells[2].text, "64") &&
           "a stored value past the length shows as the length");
    in.length = 128;
    page_model_make(&m, &in);
    assert(m.cells[2].max == 128 && m.cells[2].value == 100);
}

static void a_choice_shows_its_label(void)
{
    track_setting s = setting_of(1, 1, 4, 2, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_model m;
    page_model_make(&m, &in);
    assert(same(m.cells[1].text, "Gravity") && m.cells[1].value == 1);
    assert(same(m.cells[3].label, "Map") && same(m.cells[3].text, "Broken") &&
           m.cells[3].value == 2 && m.cells[3].max == 2);
}

static void parameters_three_and_four_are_on_a_second_page_and_nothing_is_repeated(void)
{
    track_setting s = setting_of(2, 1, 3, -2, 1, 9);
    page_input in = input_for(&s, 16, 0);
    page_model m;
    page_model_make(&m, &in);
    assert(m.pages == 2 && m.page == 0);
    assert(m.cells[0].toggle && same(m.cells[1].text, "Quad"));
    assert(same(m.cells[2].label, "Alpha") && same(m.cells[3].label, "Beta") &&
           same(m.cells[3].text, "-2"));
    assert(page_model_step(&m, 1) == 1 && page_model_step(&m, -1) == 0 && "nothing wraps");
    in.page = 1;
    page_model_make(&m, &in);
    assert(m.page == 1 && !m.cells[0].toggle && same(m.cells[0].label, "Gamma") &&
           same(m.cells[0].text, "Offbeat-led"));
    assert(same(m.cells[1].label, "Delta") && same(m.cells[1].text, "9") && m.cells[1].max == 16);
    assert(!m.cells[2].used && !m.cells[3].used && "ON and the generator are not repeated");
    assert(page_model_step(&m, 1) == 1 && page_model_step(&m, -1) == 0);
    in.page = 7;
    page_model_make(&m, &in);
    assert(m.page == 1 && "a page past the end is the last one");
    s = setting_of(0, 1, 1, 1, 0, 0);
    in = input_for(&s, 16, 1);
    page_model_make(&m, &in);
    assert(m.pages == 1 && m.page == 0 && page_model_step(&m, 1) == 0 &&
           page_model_step(&m, -1) == 0 && "a generator with two parameters or fewer has one page");
}

static void a_track_another_module_owns_says_so(void)
{
    track_setting s = setting_of(0, 1, 4, 0, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_model m;
    in.taken = 1;
    page_model_make(&m, &in);
    assert(m.state == PAGE_TAKEN && same(m.title, "T3 SPIRAL TAKEN") && m.cells[2].used);
    s.on = 0;
    page_model_make(&m, &in);
    assert(m.state == PAGE_EDIT && same(m.title, "T3 SPIRAL") &&
           "a track that is off is not taken");
}

static void a_missing_generator_says_so_and_on_and_the_generator_can_still_be_set(void)
{
    track_setting s = {.on = 1, .generator = 0, .gone = 1};
    page_input in = input_for(&s, 16, 0);
    page_model m;
    page_edit e;
    page_model_make(&m, &in);
    assert(m.state == PAGE_GONE && same(m.title, "T3 NO GENERATOR"));
    assert(m.cells[0].toggle && m.cells[0].value == 1 && "ON still shows");
    assert(m.cells[1].used && same(m.cells[1].text, "?") && !m.cells[2].used && m.pages == 1);
    assert(page_model_turn(&e, &in, 0, -1, 0, 0) && e.on == 0 && e.generator == 0 &&
           "ON can be switched off");
    assert(page_model_turn(&e, &in, 1, -1, 0, 0) && e.generator == &table[0] && !e.has_value &&
           e.on == 1);
    assert(page_model_turn(&e, &in, 1, 3, 0, 0) && e.generator == &table[0]);
    assert(!page_model_turn(&e, &in, 2, 1, 0, 0) && "no parameter cell");
}

static void no_project_or_track_has_no_cells(void)
{
    page_input in = {.generators = table, .generator_count = 3, .track = -2};
    page_model m;
    page_edit e;
    page_model_make(&m, &in);
    assert(m.state == PAGE_NO_TRACK && !m.cells[0].used && !m.cells[1].used && m.pages == 0);
    assert(same(m.title, "NO TRACK") && m.step_count == 0);
    assert(!page_model_turn(&e, &in, 0, 1, 0, 0) && !page_model_turn(&e, &in, 1, 1, 0, 0));
}

static void turning_on_right_switches_on_and_left_off_and_more_does_nothing(void)
{
    track_setting s = setting_of(0, 0, 4, 10, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_edit e;
    assert(page_model_turn(&e, &in, 0, 1, 0, 0) && e.on == 1 && e.generator == &table[0] &&
           !e.has_value);
    assert(page_model_turn(&e, &in, 0, 5, 1, 0) && e.on == 1 && "any amount to the right is on");
    s.on = 1;
    assert(!page_model_turn(&e, &in, 0, 1, 0, 0) && "already on: more turning does nothing");
    assert(!page_model_turn(&e, &in, 0, 7, 1, 0));
    assert(page_model_turn(&e, &in, 0, -1, 0, 0) && e.on == 0);
    s.on = 0;
    assert(!page_model_turn(&e, &in, 0, -3, 0, 0) && "already off");
    assert(!page_model_turn(&e, &in, 0, 0, 0, 0) && "no detent");
}

static void func_with_on_turned_left_on_a_driven_track_is_a_freeze(void)
{
    track_setting s = setting_of(0, 1, 4, 10, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_edit e;
    assert(page_model_turn(&e, &in, 0, -1, 0, 1) && e.freeze && e.on == 0 && !e.has_value &&
           e.generator == &table[0]);
    assert(page_model_turn(&e, &in, 0, -1, 0, 0) && !e.freeze && e.on == 0 &&
           "without FUNC it only switches off");
    assert(page_model_turn(&e, &in, 0, -4, 1, 1) && e.freeze && "any amount to the left");
    assert(!page_model_turn(&e, &in, 0, 1, 0, 1) && "right with FUNC: already on, nothing");
    assert(page_model_turn(&e, &in, 1, 1, 0, 1) && !e.freeze && e.on == 1 &&
           "FUNC with another cell turns it as without");
    assert(page_model_turn(&e, &in, 2, 1, 0, 1) && !e.freeze && e.has_value);
    s.on = 0;
    assert(!page_model_turn(&e, &in, 0, -1, 0, 1) && "off already: nothing to freeze");
    assert(page_model_turn(&e, &in, 0, 1, 0, 1) && !e.freeze && e.on == 1 &&
           "right with FUNC switches on as without");
    s.on = 1;
    in.taken = 1;
    assert(page_model_turn(&e, &in, 0, -1, 0, 1) && !e.freeze && e.on == 0 &&
           "another module owns the track: mantra drives nothing to freeze");
    in.taken = 0;
    s = (track_setting){.on = 1, .generator = 0, .gone = 1};
    assert(page_model_turn(&e, &in, 0, -1, 0, 1) && !e.freeze && e.on == 0 &&
           "a generator this build lacks: not driven");
}

static void a_turn_steps_one_detent_and_a_coarse_turn_more(void)
{
    track_setting s = setting_of(0, 1, 4, 10, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_edit e;
    assert(page_model_turn(&e, &in, 2, 1, 0, 0) && e.generator == &table[0] && e.has_value &&
           e.param == 0 && e.value == 5 && e.on == 1 && "a turn keeps the track on");
    assert(page_model_turn(&e, &in, 2, -3, 0, 0) && e.param == 0 && e.value == 1);
    assert(page_model_turn(&e, &in, 2, 1, 1, 0) && e.param == 0 && e.value == 12);
    assert(page_model_turn(&e, &in, 2, -1, 1, 0) && e.param == 0 && e.value == 0 &&
           "a coarse turn clamps at the range");
    assert(page_model_turn(&e, &in, 3, 2, 0, 0) && e.has_value && e.param == 1 && e.value == 12 &&
           "only the turned value is given");
    s.on = 0;
    assert(page_model_turn(&e, &in, 2, 1, 0, 0) && e.on == 0 && "and off");
}

static void a_turn_is_held_to_the_range_and_a_blocked_turn_changes_nothing(void)
{
    track_setting s = setting_of(0, 1, 16, 127, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_edit e;
    assert(!page_model_turn(&e, &in, 2, 1, 0, 0) && "density is at the length");
    assert(!page_model_turn(&e, &in, 2, 5, 1, 0));
    assert(!page_model_turn(&e, &in, 3, 1, 0, 0) && "offset is at 127");
    assert(page_model_turn(&e, &in, 3, -1000, 1, 0) && e.param == 1 && e.value == 0);
    assert(page_model_turn(&e, &in, 2, -1000000, 1, 0) && e.param == 0 && e.value == 0);
    assert(page_model_turn(&e, &in, 3, 2000000000, 1, 0) == 0);
    s = setting_of(0, 1, 0, 0, 0, 0);
    assert(!page_model_turn(&e, &in, 2, -1, 0, 0) && "at the least");
    assert(!page_model_turn(&e, &in, 2, 0, 0, 0) && "no detent");
    assert(!page_model_turn(&e, &in, 4, 1, 0, 0) && !page_model_turn(&e, &in, 7, 1, 0, 0) &&
           "encoders E to H have no cell");
}

static void a_value_past_the_length_turns_from_the_length(void)
{
    track_setting s = setting_of(0, 1, 100, 0, 0, 0);
    page_input in = input_for(&s, 12, 0);
    page_edit e;
    assert(!page_model_turn(&e, &in, 2, 1, 0, 0) && "density shows 12 and cannot rise");
    assert(page_model_turn(&e, &in, 2, -1, 0, 0) && e.param == 0 && e.value == 11);
}

static void a_choice_steps_by_one_even_when_coarse(void)
{
    track_setting s = setting_of(1, 1, 4, 0, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_edit e;
    assert(page_model_turn(&e, &in, 3, 1, 1, 0) && e.param == 1 && e.value == 1 && e.has_value &&
           e.param == 1);
    assert(page_model_turn(&e, &in, 3, 5, 1, 0) && e.param == 1 && e.value == 2 &&
           "held to the last choice");
    s.values[1] = 2;
    assert(!page_model_turn(&e, &in, 3, 1, 0, 0));
}

static void knob_b_steps_through_the_generators_and_stops_at_the_ends(void)
{
    track_setting s = setting_of(0, 1, 4, 0, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_edit e;
    assert(!page_model_turn(&e, &in, 1, -1, 0, 0) && "spiral is the first");
    assert(page_model_turn(&e, &in, 1, 1, 0, 0) && e.generator == &table[1] && !e.has_value &&
           e.on == 1 && "no values: the ones stored for it stay");
    assert(page_model_turn(&e, &in, 1, 5, 1, 0) && e.generator == &table[2] && "held to the last");
    s = setting_of(2, 1, 0, 0, 0, 0);
    assert(!page_model_turn(&e, &in, 1, 1, 0, 0));
    assert(page_model_turn(&e, &in, 1, -1, 0, 0) && e.generator == &table[1]);
    in.generator_count = 0;
    assert(!page_model_turn(&e, &in, 1, 1, 0, 0) && "an empty table");
}

static void a_turn_on_the_second_page_changes_the_third_and_fourth_parameter(void)
{
    track_setting s = setting_of(2, 1, 3, -2, 1, 9);
    page_input in = input_for(&s, 16, 1);
    page_edit e;
    assert(page_model_turn(&e, &in, 1, -4, 0, 0) && e.generator == &table[2] && e.has_value &&
           e.param == 3 && e.value == 5 && "B is the fourth parameter, given alone");
    assert(page_model_turn(&e, &in, 0, 1, 0, 0) && e.has_value && e.param == 2 && e.value == 2 &&
           "on the second page A is the third parameter");
    assert(!page_model_turn(&e, &in, 2, 1, 0, 0) && !page_model_turn(&e, &in, 3, 1, 0, 0) &&
           "C and D are empty on the second page");
    in.page = 0;
    assert(page_model_turn(&e, &in, 2, 1, 0, 0) && e.has_value && e.param == 0 && e.value == 4 &&
           "on the first page C is the first parameter");
}

static void the_title_names_the_generator_in_capitals(void)
{
    track_setting s = setting_of(1, 1, 4, 0, 0, 0);
    page_input in = input_for(&s, 16, 0);
    page_model m;
    page_model_make(&m, &in);
    assert(same(m.title, "T3 GRAVITY"));
    in.track = 15;
    page_model_make(&m, &in);
    assert(same(m.title, "T16 GRAVITY"));
}

static void the_row_is_the_page_the_trig_keys_show_and_stops_at_the_length(void)
{
    track_setting s = setting_of(1, 1, 4, 0, 0, 0);
    page_input in = input_for(&s, 40, 0);
    page_model m;
    in.position = PAGE_NO_PLAYHEAD;
    in.steps_page = 0;
    page_model_make(&m, &in);
    assert(m.first_step == 0 && m.step_count == 16 && m.playhead == PAGE_NO_PLAYHEAD);
    in.steps_page = 1;
    page_model_make(&m, &in);
    assert(m.first_step == 16 && m.step_count == 16);
    in.steps_page = 2;
    page_model_make(&m, &in);
    assert(m.first_step == 32 && m.step_count == 8 && "steps past the length are not drawn");
    in.steps_page = 3;
    page_model_make(&m, &in);
    assert(m.step_count == 0 && "a page past the end of a shortened track has no steps");
    in = input_for(&s, 12, 0);
    in.position = PAGE_NO_PLAYHEAD;
    page_model_make(&m, &in);
    assert(m.step_count == 12 && "a 12-step track");
    in.steps_page = -1;
    page_model_make(&m, &in);
    assert(m.step_count == 0 && m.playhead == PAGE_NO_PLAYHEAD &&
           "no row when the page is not known");
}

static void the_playhead_is_marked_only_when_it_is_on_the_page(void)
{
    track_setting s = setting_of(1, 1, 4, 0, 0, 0);
    page_input in = input_for(&s, 48, 0);
    page_model m;
    in.steps_page = 1;
    in.position = 20;
    page_model_make(&m, &in);
    assert(m.playhead == 4 && "step 20 is the fifth box of page 1");
    in.position = 3;
    page_model_make(&m, &in);
    assert(m.playhead == PAGE_NO_PLAYHEAD && "on another page");
    in.position = 16;
    page_model_make(&m, &in);
    assert(m.playhead == 0);
    in.position = 31;
    page_model_make(&m, &in);
    assert(m.playhead == 15);
    in.position = 32;
    page_model_make(&m, &in);
    assert(m.playhead == PAGE_NO_PLAYHEAD);
    in.position = PAGE_NO_PLAYHEAD;
    page_model_make(&m, &in);
    assert(m.playhead == PAGE_NO_PLAYHEAD && "stopped");
}

int main(void)
{
    build_table();
    the_title_names_the_generator_in_capitals();
    the_row_is_the_page_the_trig_keys_show_and_stops_at_the_length();
    the_playhead_is_marked_only_when_it_is_on_the_page();
    spiral_cells();
    length_ends_a_length_parameter();
    a_choice_shows_its_label();
    parameters_three_and_four_are_on_a_second_page_and_nothing_is_repeated();
    a_track_another_module_owns_says_so();
    a_missing_generator_says_so_and_on_and_the_generator_can_still_be_set();
    no_project_or_track_has_no_cells();
    turning_on_right_switches_on_and_left_off_and_more_does_nothing();
    func_with_on_turned_left_on_a_driven_track_is_a_freeze();
    a_turn_steps_one_detent_and_a_coarse_turn_more();
    a_turn_is_held_to_the_range_and_a_blocked_turn_changes_nothing();
    a_value_past_the_length_turns_from_the_length();
    a_choice_steps_by_one_even_when_coarse();
    knob_b_steps_through_the_generators_and_stops_at_the_ends();
    a_turn_on_the_second_page_changes_the_third_and_fourth_parameter();
    return 0;
}
