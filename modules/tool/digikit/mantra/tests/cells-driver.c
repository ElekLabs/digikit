/* Host driver for the pure files of the device page of digikit/mantra: the cells of a track's setting over a generator table (mantra_cells.c: ranges, feels, faces and what a new value stores), the title
 * (page_title.c) and the row of steps (mantra_steps.c, its model). No settings, no behaviour of a knob (that is `dk_focus`, tested in dkcontrols and over the page in page-driver.c). The table is the module's own
 * (spiral, gravity) and a made-up generator with four parameters. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/page/gen/page_consts.h>

#include "../src/c/mantra_cells.h"
#include "../src/c/mantra_steps.h"
#include "../src/c/page_title.h"

static const char *const maps[] = {"Four on the floor", "Offbeat-led", "Broken"};
static const dk_generator_param four_params[4] = {
    {"a", "Alpha", DK_GENERATOR_VALUE, 0, 9, 1, 0, 0},
    {"b", "Beta", DK_GENERATOR_VALUE, -32, 31, 0, 0, 0},
    {"c", "Gamma", DK_GENERATOR_CHOICE, 0, 2, 0, 3, maps},
    {"d", "Delta", DK_GENERATOR_VALUE, 0, 64, 4, 0, 0},
};
/* The module's generators, then the made-up one. */
static dk_generator_info table[3];
enum { SPIRAL, GRAVITY, QUAD };

static void build_table(void)
{
    const dk_generator_info *real_spiral = generators_find_name("spiral");
    const dk_generator_info *real_gravity = generators_find_name("gravity");
    assert(real_spiral && real_gravity);
    table[SPIRAL] = *real_spiral;
    table[GRAVITY] = *real_gravity;
    table[QUAD] = (dk_generator_info){"quad", "Quad", "", 4, four_params, 0};
}

static track_setting setting_of(uint32_t index, uint32_t on, int32_t a, int32_t b, int32_t c,
                                int32_t d)
{
    track_setting s = {.on = on, .generator = &table[index], .values = {a, b, c, d}};
    return s;
}

static track_input input_for(const track_setting *s, uint32_t length)
{
    return (track_input){.generators = table,
                         .generator_count = 3,
                         .track = 2,
                         .setting = s,
                         .length = length,
                         .position = PAGE_NO_PLAYHEAD};
}

static int same(const char *a, const char *b)
{
    return strcmp(a, b) == 0;
}

static void is_cell(const track_input *in, uint32_t index, uint32_t feel, int32_t min, int32_t max,
                    int32_t value)
{
    dk_cell c;
    track_cells_fill(in, index, &c);
    assert(!c.is_choice && c.feel == feel && c.min == min && c.max == max && c.value == value);
}

static track_cell_face face(const track_input *in, uint32_t index)
{
    track_cell_face f;
    track_cells_face(in, index, &f);
    return f;
}

static void stepped_cells_and_large_numbers(void)
{
    track_setting s = setting_of(SPIRAL, 1, 6, 3, 0, 0);
    track_input in = input_for(&s, 12);
    assert(track_cells_count(&in) == 4);
    is_cell(&in, 0, DK_FEEL_STEPPED, 0, 1, 1);
    is_cell(&in, 1, DK_FEEL_STEPPED, 0, 2, SPIRAL);
    /* density and offset have a large declared range: the stock encoder role, in words; density ends at the length */
    is_cell(&in, 2, DK_ROW_ENCODER, 0, 12 * 256, 6 * 256);
    is_cell(&in, 3, DK_ROW_ENCODER, 0, 127 * 256, 3 * 256);
    s = setting_of(QUAD, 0, 3, -2, 1, 9);
    in = input_for(&s, 16);
    assert(track_cells_count(&in) == 6 && "four parameters: two cells on a second page");
    is_cell(&in, 0, DK_FEEL_STEPPED, 0, 1, 0);
    is_cell(&in, 2, DK_FEEL_STEPPED, 0, 9, 3);
    is_cell(&in, 3, DK_FEEL_STEPPED, -32, 31, -2);         /* 63 wide: the widest stepped class */
    is_cell(&in, 4, DK_FEEL_STEPPED, 0, 2, 1);             /* a choice */
    is_cell(&in, 5, DK_ROW_ENCODER, 0, 64 * 256, 9 * 256); /* 64 wide */
}

static void faces_show_labels_and_values(void)
{
    track_setting s = setting_of(SPIRAL, 1, 6, 3, 0, 0);
    track_input in = input_for(&s, 12);
    track_cell_face f = face(&in, 0);
    assert(f.toggle && same(f.label, "On") && same(f.text, "ON") && f.value == 1 && f.max == 1);
    f = face(&in, 1);
    assert(!f.toggle && same(f.label, "Gen") && same(f.text, "Spiral") && f.value == 0 &&
           f.max == 2);
    f = face(&in, 2);
    assert(same(f.label, "Density") && same(f.text, "6") && f.value == 6 && f.max == 12);
    f = face(&in, 3);
    assert(same(f.label, "Offset") && same(f.text, "3") && f.max == 127);
    s.on = 0;
    assert(same(face(&in, 0).text, "OFF"));
    s = setting_of(GRAVITY, 1, 4, 2, 0, 0);
    f = face(&in, 3);
    assert(same(f.label, "Map") && same(f.text, "Broken") && f.value == 2 && f.max == 2);
}

static void a_value_past_the_length_shows_as_the_length(void)
{
    track_setting s = setting_of(SPIRAL, 0, 100, 0, 0, 0);
    track_input in = input_for(&s, 0);
    assert(face(&in, 2).max == 128 && face(&in, 2).value == 100 &&
           "with no length the declared range holds");
    in.length = 64;
    assert(face(&in, 2).max == 64 && face(&in, 2).value == 64 && same(face(&in, 2).text, "64"));
    is_cell(&in, 2, DK_ROW_ENCODER, 0, 64 * 256, 64 * 256);
}

static void no_track_has_no_cells_and_a_gone_generator_has_two(void)
{
    track_input in = {.generators = table, .generator_count = 3, .track = -2};
    page_edit e;
    assert(track_cells_count(&in) == 0 && !track_cells_edit(&e, &in, 0, 1, 0));
    track_setting s = {.on = 1, .generator = 0, .gone = 1};
    in = input_for(&s, 16);
    assert(track_cells_count(&in) == 2 && same(face(&in, 1).text, "?"));
    /* a step either way from where the cell stands picks the first generator */
    dk_cell c;
    track_cells_fill(&in, 1, &c);
    assert(c.value == 1 && c.min == 0 && c.max == 2);
    for (int32_t to = 0; to <= 2; to += 2)
        assert(track_cells_edit(&e, &in, 1, to, 0) && e.generator == &table[0] && !e.has_value &&
               e.on == 1);
    assert(!track_cells_edit(&e, &in, 1, 1, 0));
    assert(track_cells_edit(&e, &in, 0, 0, 0) && e.on == 0 && e.generator == 0 &&
           "ON can be switched off and the stored generator stays");
    assert(!track_cells_edit(&e, &in, 2, 1, 0) && "no parameter cell");
}

static void on_and_freeze(void)
{
    track_setting s = setting_of(SPIRAL, 0, 4, 10, 0, 0);
    track_input in = input_for(&s, 16);
    page_edit e;
    assert(track_cells_edit(&e, &in, 0, 1, 0) && e.on == 1 && e.generator == &table[0] &&
           !e.has_value && !e.freeze);
    assert(!track_cells_edit(&e, &in, 0, 0, 1) && "off already: nothing to freeze");
    s.on = 1;
    assert(!track_cells_edit(&e, &in, 0, 1, 0));
    assert(track_cells_edit(&e, &in, 0, 0, 1) && e.freeze && e.on == 0);
    assert(track_cells_edit(&e, &in, 0, 0, 0) && !e.freeze && e.on == 0);
    assert(track_cells_edit(&e, &in, 2, 5 * 256, 1) && !e.freeze && "FUNC changes no other cell");
    in.taken = 1;
    assert(track_cells_edit(&e, &in, 0, 0, 1) && !e.freeze &&
           "another module owns the track: mantra drives nothing to freeze");
}

static void a_new_value_stores_one_parameter_or_the_generator(void)
{
    track_setting s = setting_of(SPIRAL, 1, 4, 10, 0, 0);
    track_input in = input_for(&s, 16);
    page_edit e;
    assert(track_cells_edit(&e, &in, 2, 5 * 256, 0) && e.has_value && e.param == 0 &&
           e.value == 5 && e.on == 1 && e.generator == &table[0]);
    assert(!track_cells_edit(&e, &in, 2, 4 * 256, 0) && "the value it has");
    assert(track_cells_edit(&e, &in, 3, 0, 0) && e.param == 1 && e.value == 0);
    assert(track_cells_edit(&e, &in, 1, GRAVITY, 0) && e.generator == &table[GRAVITY] &&
           !e.has_value && "no values: the ones stored for it stay");
    s = setting_of(QUAD, 1, 3, -2, 1, 9);
    assert(track_cells_edit(&e, &in, 4, 2, 0) && e.param == 2 && e.value == 2);
    assert(track_cells_edit(&e, &in, 5, 10 * 256, 0) && e.param == 3 && e.value == 10);
}

static void the_title(void)
{
    char title[PAGE_TITLE_MAX];
    track_setting s = setting_of(GRAVITY, 1, 4, 0, 0, 0);
    track_input in = input_for(&s, 16);
    page_title_make(title, &in);
    assert(same(title, "T3 GRAVITY") && page_title_state(&in) == PAGE_EDIT);
    in.taken = 1;
    page_title_make(title, &in);
    assert(same(title, "T3 GRAVITY TAKEN"));
    s.on = 0;
    assert(page_title_state(&in) == PAGE_EDIT && "a track that is off is not taken");
    in.track = 15;
    in.taken = 0;
    page_title_make(title, &in);
    assert(same(title, "T16 GRAVITY"));
    s.generator = 0;
    page_title_make(title, &in);
    assert(same(title, "T16 NO GENERATOR"));
    in.track = -1;
    page_title_make(title, &in);
    assert(same(title, "NO TRACK"));
}

static void the_row_is_the_page_the_trig_keys_show_and_stops_at_the_length(void)
{
    track_setting s = setting_of(GRAVITY, 1, 4, 0, 0, 0);
    track_input in = input_for(&s, 40);
    in.steps_page = 1;
    mantra_steps r = mantra_steps_make(&in);
    assert(r.first == 16 && r.count == 16 && r.playhead == PAGE_NO_PLAYHEAD);
    in.steps_page = 2;
    r = mantra_steps_make(&in);
    assert(r.first == 32 && r.count == 8 && "steps past the length are not drawn");
    in.steps_page = 3;
    assert(mantra_steps_make(&in).count == 0 && "a page past the end of a shortened track");
    in.steps_page = -1;
    assert(mantra_steps_make(&in).count == 0 && "no row when the page is not known");
}

static void the_playhead_is_marked_only_when_it_is_on_the_page(void)
{
    track_setting s = setting_of(GRAVITY, 1, 4, 0, 0, 0);
    track_input in = input_for(&s, 48);
    in.steps_page = 1;
    const int32_t at[] = {20, 16, 31, 3, 32, PAGE_NO_PLAYHEAD};
    const int32_t box[] = {4, 0, 15, -1, -1, -1};
    for (uint32_t i = 0; i < sizeof at / sizeof at[0]; ++i) {
        in.position = at[i];
        assert(mantra_steps_make(&in).playhead == box[i]);
    }
}

int main(void)
{
    build_table();
    stepped_cells_and_large_numbers();
    faces_show_labels_and_values();
    a_value_past_the_length_shows_as_the_length();
    no_track_has_no_cells_and_a_gone_generator_has_two();
    on_and_freeze();
    a_new_value_stores_one_parameter_or_the_generator();
    the_title();
    the_row_is_the_page_the_trig_keys_show_and_stops_at_the_length();
    the_playhead_is_marked_only_when_it_is_on_the_page();
    return 0;
}
