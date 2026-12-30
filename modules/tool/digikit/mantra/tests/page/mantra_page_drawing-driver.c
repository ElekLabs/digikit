/* Host test of the device page: what it draws. */
#undef NDEBUG
#include "fakes/fake-page.h"

/* The steps row: group g at x 22 + 26g, y 46; boxes 5 x 8, 6 apart. The playhead bar is at y 55. */
enum { ROW_Y = 46, BOX_W = 5, BOX_H = 8, BAR_Y = 55 };
static int32_t box_x(uint32_t at)
{
    return 22 + (int32_t)(at / 4u) * 26 + (int32_t)(at % 4u) * 6;
}
/* The place of a step: a filled box, an outline, the dot of a step with no trig, or nothing. */
enum { NOTHING, OUTLINE, FILLED, DOT };
static int box_kind(uint32_t at)
{
    const int32_t x = box_x(at);
    uint32_t lit = 0;
    for (int32_t dy = 0; dy < BOX_H; ++dy)
        for (int32_t dx = 0; dx < BOX_W; ++dx)
            lit += canvas.px[ROW_Y + dy][x + dx];
    if (lit == 2u && canvas.px[ROW_Y + 3][x + 2] && canvas.px[ROW_Y + 4][x + 2])
        return DOT;
    return lit == BOX_W * BOX_H                    ? FILLED
           : lit == 2u * BOX_W + 2u * (BOX_H - 2u) ? OUTLINE
           : lit                                   ? -1
                                                   : NOTHING;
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
        n += box_kind(at) != NOTHING;
    return n;
}
static uint32_t filled_boxes(void)
{
    uint32_t n = 0;
    for (uint32_t at = 0; at < 16; ++at)
        n += box_kind(at) == FILLED;
    return n;
}

static void every_step_has_a_trig(void)
{
    memset(trigs_state.trig, 0xff, sizeof trigs_state.trig);
}

static void the_page_shows_the_selected_track(void)
{
    begin();
    every_step_has_a_trig();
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

static void the_value_of_a_turned_cell_gives_way_to_its_label(void)
{
    begin();
    nudge(2, 1);
    frame();
    assert(fake_has_text(&canvas, "5") && !fake_has_text(&canvas, "Dens"));
    dk_focus_host_set_now(5u * 1500u);
    frame();
    assert(fake_has_text(&canvas, "Dens") && !fake_has_text(&canvas, "5") &&
           "5 s after the turn the label is back, with no event");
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

static void the_row_is_the_steps_the_trig_keys_show(void)
{
    begin();
    every_step_has_a_trig();
    nudge(0, 1);
    frame();
    /* stopped: the row shows pass 0, every fourth step */
    position_result = DK_E_STATE;
    frame();
    assert(boxes_drawn() == 16 && filled_boxes() == 4 && box_kind(0) == FILLED &&
           box_kind(4) == FILLED && box_kind(1) == OUTLINE &&
           "16 steps, in four groups of four under the four knobs");
    assert(bars() == 0 && "no playhead while stopped");
    page_result = 0;
    track_steps = 12;
    frame();
    assert(boxes_drawn() == 12 && box_kind(11) != NOTHING && box_kind(12) == NOTHING &&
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
    position_result = DK_E_STATE;
    frame();
    assert(bars() == 0 && "stopped: no playhead");
}

static void a_playing_step_and_a_resting_one_stay_apart_under_the_playhead(void)
{
    begin();
    every_step_has_a_trig();
    set_on(0, 1, "quad");
    mantra_sync();
    pass_fn(pass_arg, 0u << 4 | 0u);
    pass_fn(pass_arg, 1u << 4 | 0u);
    uint32_t pass;
    uint8_t mask[GENERATOR_MASK_BYTES];
    assert(mantra_current_steps(0, &pass, mask) == 1);
    position_result = 0;
    for (uint32_t step = 0; step < 2; ++step) {
        position_step = step;
        frame();
        const int played = (mask[step >> 3] >> (step & 7)) & 1;
        assert(bar_under(step) && box_kind(step) == (played ? FILLED : OUTLINE) &&
               "the bar does not change the box: filled when it plays, an outline when it rests");
    }
    assert(filled_boxes() == 8 && "quad plays every other step");
}

static void after_a_pass_starts_the_page_shows_its_steps_and_after_a_stop_pass_0(void)
{
    begin();
    every_step_has_a_trig();
    set_on(0, 1, "quad");
    mantra_sync();
    pass_fn(pass_arg, 0u << 4 | 0u);
    uint32_t pass;
    uint8_t mask[GENERATOR_MASK_BYTES];
    assert(mantra_current_steps(0, &pass, mask) == 1 && pass == 0);
    uint32_t played = 0;
    for (uint32_t s = 0; s < 16; ++s)
        played += (mask[s >> 3] >> (s & 7)) & 1u;
    frame();
    assert(filled_boxes() == played);
    pass_fn(pass_arg, 1u << 4 | 0u);
    pass_fn(pass_arg, 2u << 4 | 0u);
    assert(mantra_current_steps(0, &pass, mask) == 1 && pass == 2);
    position_result = DK_E_STATE;
    uint8_t first[GENERATOR_MASK_BYTES];
    assert(mantra_current_steps(0, &pass, first) == 1 && pass == 0 &&
           "stopped: the first pass again");
    generators_make_steps(&dk_generators[1], stored(0).values, 0, 16, 0, mask);
    assert(memcmp(first, mask, GENERATOR_MASK_BYTES) == 0);
}

static void a_step_with_no_trig_is_a_dot_also_on_the_last_page(void)
{
    begin();
    set_on(0, 1, "duo"); /* picks every fourth step */
    track_steps = 20;
    mantra_sync();
    position_result = DK_E_STATE;
    /* trigs on steps 0, 1, 16 and 17; the trig on step 4 is muted */
    trigs_state.trig[0] = 0x13;
    trigs_state.muted[0] = 0x10;
    trigs_state.trig[2] = 0x03;
    frame();
    assert(boxes_drawn() == 16 && box_kind(0) == FILLED && box_kind(1) == OUTLINE &&
           box_kind(2) == DOT && box_kind(4) == DOT && "a muted trig is no trig");
    page_result = 1;
    frame();
    assert(boxes_drawn() == 4 && box_kind(0) == FILLED && box_kind(1) == OUTLINE &&
           box_kind(2) == DOT && box_kind(3) == DOT && "the last page: steps 16 to 19");
    position_result = 0;
    pass_fn(pass_arg, 0u << 4 | 0u);
    position_step = 18;
    frame();
    assert(bar_under(2) && box_kind(2) == DOT && bars() == BOX_W &&
           "the bar is under a step with no trig too");
}

static void unknown_trigs_give_no_row(void)
{
    begin();
    trigs_result = DK_E_BUSY;
    frame();
    assert(boxes_drawn() == 0 && bars() == 0);
}

int main(void)
{
    the_page_shows_the_selected_track();
    the_value_of_a_turned_cell_gives_way_to_its_label();
    the_knobs_are_where_the_stock_parameter_page_has_them();
    the_row_is_the_steps_the_trig_keys_show();
    the_playhead_is_a_bar_under_its_box_when_it_is_on_the_page();
    a_playing_step_and_a_resting_one_stay_apart_under_the_playhead();
    after_a_pass_starts_the_page_shows_its_steps_and_after_a_stop_pass_0();
    a_step_with_no_trig_is_a_dot_also_on_the_last_page();
    unknown_trigs_give_no_row();
    return 0;
}
