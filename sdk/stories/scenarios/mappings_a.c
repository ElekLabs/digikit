/* PROTOTYPE (lane/mappings-look, never merged). Direction A, "browser": the MODULES browser look. A grouped list whose selected row opens into the tall block with a
   range meter; one mapping is a stock parameter page; learn is a strip on the top edge. */
#include "mappings-look/kit.h"

typedef struct ma_row {
    const char *name, *track, *source, *full;
    const mk_icon *icon;
    int value, from, to, live;
} ma_row;

static const ma_row ma_rows[] = {
    {"CUTOFF", "T1", "CC 74", "CC 74  CH 1", &mk_cc, 64, 20, 110, 1},
    {"DECAY", "T1", "CC 75", "CC 75  CH 1", &mk_cc, 40, 0, 127, 0},
    {"DELAY TIME", "FX", "NRPN 1:20", "NRPN 1:20", &mk_nrpn, 90, 30, 100, 0},
    {"NEXT MANTRA", "T2", "TRK+PAGE", "TRK+PAGE", &mk_key, 0, 0, 127, 0},
    {"SHOT START", "T4", "CC 20", "CC 20  CH 2", &mk_cc, 0, 0, 127, 0},
    {"RANDOMIZE", "T2", "NOTE C3", "NOTE C3  CH 1", &mk_note, 0, 0, 127, 0},
};
enum { MA_ROWS = 6 };

static const char *ma_group(const char *track)
{
    if (!strcmp(track, "FX"))
        return "FX";
    if (!strcmp(track, "T1"))
        return "TRACK 1";
    if (!strcmp(track, "T2"))
        return "TRACK 2";
    return "TRACK 4";
}

static void ma_header(const dk_canvas *c, int y, const char *text)
{
    c->text(c, 3, y, text);
    c->fill_rect(c, 3 + mk_w(c, text) + 4, y + 2, 118, y + 2, 1);
}

static void ma_line(const dk_canvas *c, int y, const ma_row *r)
{
    mk_put(c, 3, y - 1, r->icon, 1);
    c->text(c, 13, y, r->name);
    mk_right(c, 118, y, r->source);
}

/* the list with the cursor on `at`: the row or header above, the tall block, its range meter, the rows below */
static void ma_list(const dk_canvas *c, int at, int clash)
{
    const ma_row *r = &ma_rows[at];
    dk_sub_canvas block, bar;
    char from[12], to[12];
    mk_title(c, "MAPPINGS");
    if (at == 0 || strcmp(ma_rows[at - 1].track, r->track))
        ma_header(c, 9, ma_group(r->track));
    else
        ma_line(c, 9, &ma_rows[at - 1]);

    block = dk_canvas_sub(c, 1, 16, 119, 20);
    dk_selection_block_draw(&block.canvas, clash ? "CC 20  CH 2" : r->full,
                            clash ? "CLASH" : r->track, r->name, 0, 0);
    mk_put(c, 109, 24, clash ? &mk_warn : r->icon, 0);
    if (r->live) {
        /* a message just came in: the lamp beside the source */
        int x = 1 + 3 + mk_w(c, r->full) + 3;
        c->fill_rect(c, x, 18, x + 3, 20, 0);
    }

    if (clash) {
        c->text(c, 3, 38, "ALSO ON FILTER FREQ");
        c->text(c, 3, 45, "YOURS WINS");
        mk_put(c, 3 + mk_w(c, "YOURS WINS") + 4, 44, &mk_tick, 1);
    } else {
        if (r->icon != &mk_key && r->icon != &mk_note) {
            dk_story_number_text(from, r->from);
            dk_story_number_text(to, r->to);
            mk_right(c, 17, 38, from);
            mk_range(c, 22, 38, 76, r->value, r->from, r->to);
            c->text(c, 103, 38, to);
        } else {
            c->text(c, 3, 38, r->icon == &mk_key ? "MODULE DEFAULT" : "PLAYS THE ACTION");
        }
        if (at + 1 < MA_ROWS) {
            if (strcmp(ma_rows[at + 1].track, r->track))
                ma_header(c, 46, ma_group(ma_rows[at + 1].track));
            else
                ma_line(c, 46, &ma_rows[at + 1]);
        }
    }
    bar = dk_canvas_sub(c, 123, 9, 5, 44);
    dk_scrollbar_draw(&bar.canvas, (uint32_t)at, 3, MA_ROWS, 0);
    if (clash)
        mk_hints(c, "NO", "BACK", "FUNC+NO", "DELETE", 0, 0);
    else
        mk_hints(c, "<", "FILTER", "YES", "OPEN", ">", "LEARN");
}

/* the list moves by the device's own browser behaviour: DOWN, DOWN */
static const dk_story_entry ma_entries[MA_ROWS] = {{"a", "A"}, {"b", "B"}, {"c", "C"},
                                                   {"d", "D"}, {"e", "E"}, {"f", "F"}};
static const dk_story_step ma_move_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_RELEASE, 0, 0}, 0},
};
static const dk_story_script ma_move_script = {
    .component = DK_SCRIPT_LIST,
    .entries = ma_entries,
    .entry_count = MA_ROWS,
    .steps = ma_move_steps,
    .step_count = 2,
};

static void ma_at(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    dk_story_script_play(&ma_move_script, steps, 0, 0, &state);
    ma_list(c, (int)state.selected, 0);
}
static void ma_list_1(const dk_canvas *c)
{
    ma_at(c, 0);
}
static void ma_list_2(const dk_canvas *c)
{
    ma_at(c, 2);
}

static void ma_filter(const dk_canvas *c)
{
    static const char *const items[] = {"KEYS", "CC", "NRPN", "NOTE"};
    static const uint8_t checked[] = {1, 1, 1, 0};
    dk_side_panel_view left = {DK_PANEL_SIDE_LEFT, 1, items, 4, checked, 0, 3};
    dk_sub_canvas main = dk_canvas_sub(c, 50, 0, 78, 64);
    mk_title(&main.canvas, "MAPPINGS");
    for (int i = 0; i < MA_ROWS; i++) {
        /* NOTE is off: its row leaves the list as the box is cleared */
        if (ma_rows[i].icon == &mk_note)
            continue;
        mk_put(&main.canvas, 0, 9 + i * 9, ma_rows[i].icon, 1);
        main.canvas.text(&main.canvas, 10, 9 + i * 9, ma_rows[i].name);
    }
    dk_side_panel_draw(c, &left, 0);
}

/* ---- one mapping: a parameter page. Encoders A source, B channel, C from, D to; E saved in; H is the knob itself, live. ---- */
static const dk_cell ma_cells[4] = {
    {0, 0, 127, 74, DK_FEEL_STEPPED},
    {0, 1, 16, 1, DK_FEEL_STEPPED},
    {0, 0, 127, 20, DK_FEEL_STEPPED},
    {0, 0, 127, 110, DK_FEEL_STEPPED},
};
static const dk_story_step ma_turn_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 2, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 2, 0, 120, 0}, 0},
};
static const dk_story_script ma_turn_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = ma_cells,
    .cell_count = 4,
    .steps = ma_turn_steps,
    .step_count = 2,
};

typedef struct ma_live {
    int value, from, to;
} ma_live;

static void ma_source_picture(const dk_canvas *c, const void *arg)
{
    (void)arg;
    mk_put(c, 9, 0, &mk_cc, 1);
    c->text_in(c, 4, 9, DK_FONT_SMALL, "CC74");
}
static void ma_number_picture(const dk_canvas *c, const void *arg)
{
    mk_large_center(c, (int)c->width / 2, 1, (const char *)arg);
}
static void ma_save_picture(const dk_canvas *c, const void *arg)
{
    (void)arg;
    /* a memory chip: saved in the device, not in the project */
    c->frame_rect(c, 7, 3, 17, 13, 1);
    c->fill_rect(c, 10, 6, 14, 10, 1);
    for (int i = 9; i <= 15; i += 3) {
        c->fill_rect(c, i, 1, i, 2, 1);
        c->fill_rect(c, i, 14, i, 15, 1);
        c->fill_rect(c, 5, i - 6, 6, i - 6, 1);
        c->fill_rect(c, 18, i - 6, 19, i - 6, 1);
    }
}
static void ma_name_picture(const dk_canvas *c, const void *arg)
{
    (void)arg;
    mk_center(c, (int)c->width / 2, 4, "ABC");
    c->fill_rect(c, 6, 11, 18, 11, 1);
}
static void ma_live_picture(const dk_canvas *c, const void *arg)
{
    const ma_live *live = (const ma_live *)arg;
    mk_dial(c, (int)c->width / 2, 8, 8, live->value, live->from, live->to, 2);
}

static void ma_one_page(const dk_canvas *c, uint32_t steps)
{
    static const char *const label[8] = {"SRC", "CHAN", "FROM", "TO", "DEV", "NAME", 0, "CUTOFF"};
    dk_story_state state;
    char from[12], to[12];
    ma_live live;
    dk_story_script_play(&ma_turn_script, steps, 0, 0, &state);
    live.from = state.value[2];
    live.to = state.value[3];
    live.value = live.from + 64 * (live.to - live.from) / 127;
    dk_story_number_text(from, live.from);
    dk_story_number_text(to, live.to);
    mk_title(c, "T1 CUTOFF");
    for (int i = 0; i < 8; i++) {
        dk_sub_canvas box =
            dk_canvas_sub(c, 13 + (i % 4) * DK_PARAM_CELL_PITCH, 9 + (i / 4) * DK_PARAM_ROW_PITCH,
                          DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell = dk_param_cell_make(label[i], 0,
                                                i == 2   ? live.from
                                                : i == 3 ? live.to
                                                         : 0,
                                                0, 127);
        dk_param_picture_fn *picture = 0;
        const void *arg = 0;
        cell.selected = state.peeked == i;
        cell.value_text = i == 2 ? from : i == 3 ? to : 0;
        if (i == 0)
            picture = ma_source_picture;
        if (i == 1) {
            picture = ma_number_picture;
            arg = "1";
        }
        if (i == 4)
            picture = ma_save_picture;
        if (i == 5)
            picture = ma_name_picture;
        if (i == 7) {
            picture = ma_live_picture;
            arg = &live;
        }
        if (i == 6)
            cell.state = DK_CELL_EMPTY;
        dk_param_cell_draw_picture(&box.canvas, &cell, picture, arg, dk_story_glyph("widget/knob"),
                                   0);
    }
}
static void ma_one_1(const dk_canvas *c)
{
    ma_one_page(c, 0);
}
static void ma_one_2(const dk_canvas *c)
{
    ma_one_page(c, 2);
}

/* ---- learn: a strip on the top edge of the stock page (the knobs start at row 11), three moments, with the step pips at the right ---- */
static void ma_strip(const dk_canvas *c, int step, const mk_icon *icon, const char *text)
{
    mk_frame_round(c, 0, 0, 127, 10);
    mk_put(c, 4, 2, icon, 1);
    c->text(c, 15, 2, text);
    for (int i = 0; i < 3; i++) {
        int x = 107 + i * 6;
        if (i < step)
            c->fill_rect(c, x, 3, x + 3, 6, 1);
        else
            c->frame_rect(c, x, 3, x + 3, 6, 1);
    }
}

/* a knob with a turn arrow round it */
static const mk_icon mk_turn = {
    {".###.#.", "#...##.", "#..###.", "#..#...", "#.....#", ".#...#.", "..###.."}};

static void ma_learn_1(const dk_canvas *c)
{
    mk_stock_page(c, -1, 0);
    ma_strip(c, 1, &mk_turn, "TURN A KNOB");
    mk_badge(c, 74, 1, "NO");
    c->text(c, 88, 1, "END");
}
static void ma_learn_2(const dk_canvas *c)
{
    mk_stock_page(c, 4, "86");
    ma_strip(c, 2, &mk_cc, "NOW MOVE A CONTROL");
}
static void ma_learn_3(const dk_canvas *c)
{
    mk_stock_page(c, 4, "86");
    ma_strip(c, 3, &mk_tick, "FREQ = CC 74");
    c->text(c, 80, 2, "SAVED");
}

static void ma_empty(const dk_canvas *c)
{
    mk_title(c, "MAPPINGS");
    mk_dial(c, 39, 23, 11, 90, 30, 100, 2);
    mk_hdots(c, 55, 73, 23, 3);
    mk_controller(c, 77, 16);
    mk_large_center(c, 64, 36, "NO MAPPINGS");
    mk_hints(c, ">", "LEARN A KNOB", 0, 0, 0, 0);
}

static void ma_clash(const dk_canvas *c)
{
    ma_list(c, 4, 1);
}

static const dk_story ma_stories[] = {
    {"mappings-a1-list", ma_list_1, 0,
     "A list: grouped by track; the selected row is tall and shows its range and live value",
     DK_STORY_SCREEN},
    {"mappings-a2-list-down", ma_list_2, 0,
     "A list: DOWN (the device's list behaviour); the row above stays in view", DK_STORY_SCREEN},
    {"mappings-a3-filter", ma_filter, 0, "A list: LEFT opens the source filter", DK_STORY_SCREEN},
    {"mappings-a4-one", ma_one_1, 0,
     "A one mapping (YES): a parameter page; H is the knob, live, with its range", DK_STORY_SCREEN},
    {"mappings-a5-one-turn", ma_one_2, 0,
     "A one mapping: encoder C turned, FROM goes up and the arc shrinks", DK_STORY_SCREEN},
    {"mappings-a6-learn-1", ma_learn_1, 0,
     "A learn 1: the stock page stays; turn the knob you want", DK_STORY_SCREEN},
    {"mappings-a7-learn-2", ma_learn_2, 0, "A learn 2: the knob is taken; move the controller",
     DK_STORY_SCREEN},
    {"mappings-a8-learn-3", ma_learn_3, 0, "A learn 3: saved", DK_STORY_SCREEN},
    {"mappings-a9-empty", ma_empty, 0, "A empty: what a mapping is, and the key to make one",
     DK_STORY_SCREEN},
    {"mappings-a10-clash", ma_clash, 0, "A clash: shown on the row itself", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_mappings_a(unsigned *count)
{
    *count = (unsigned)(sizeof ma_stories / sizeof ma_stories[0]);
    return ma_stories;
}
