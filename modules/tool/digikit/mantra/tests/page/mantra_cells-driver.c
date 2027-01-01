/* Host test of mantra_cells: ranges, feels, text and edits. */
#undef NDEBUG
#include <dk/page/gen/page_consts.h>

#include "fakes/fake-track-input.h"

#include "page/mantra_cells.h"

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
    /* density and offset have a large range: the stock encoder role, in words */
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
    track_input in = {.generator_at = table_at, .generator_count = 3, .track = -2};
    page_edit e;
    assert(track_cells_count(&in) == 0 && !track_cells_edit(&e, &in, 0, 1, 0));
    track_setting s = {.on = 1, .generator = 0, .gone = 1};
    in = input_for(&s, 16);
    assert(track_cells_count(&in) == 2 && same(face(&in, 1).text, "?"));
    /* a step either way selects the first generator */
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
           "another module owns the track: mantra has nothing to freeze");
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

int main(void)
{
    build_table();
    stepped_cells_and_large_numbers();
    faces_show_labels_and_values();
    a_value_past_the_length_shows_as_the_length();
    no_track_has_no_cells_and_a_gone_generator_has_two();
    on_and_freeze();
    a_new_value_stores_one_parameter_or_the_generator();
    return 0;
}
