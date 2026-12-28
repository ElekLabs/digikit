/* PROTOTYPE (lane/mappings-look, never merged). Direction D, "the mix", calm: A's grouped list whose selected row opens up (B's key caps in it), B's big dial,
   A's learn words and step squares, A's empty state and clash. The rule: every fact once on a screen, and nothing that is not needed at that moment.
   Two densities of the list and the dial page: D1 calm, D2 calmer. */
#include "mappings-look/kit.h"

typedef struct md_map {
    const char *name, *source; /* source NULL: a key chord, `hold`+`press` */
    const char *hold, *press;
    int channel;       /* 0: none */
    const char *state; /* said in the opened row only; 0: all well */
} md_map;

typedef struct md_group {
    const char *title;
    md_map map[5];
    int count;
} md_group;

/* twelve mappings, four kinds of source */
static const md_group md_groups[3] = {
    {"TRACK 1",
     {{"CUTOFF", "CC 74", 0, 0, 1, 0},
      {"DECAY", "CC 75", 0, 0, 1, 0},
      {"GRAIN SPRAY AMT", "NRPN 127:127", 0, 0, 16, 0},
      {"SHOT START", "CC 20", 0, 0, 2, 0}},
     4},
    {"TRACK 2",
     {{"PLUCK DECAY", "CC 21", 0, 0, 1, "MODULE NOT LOADED"},
      {"FILTER PAN", "CC 10", 0, 0, 1, 0},
      {"NEXT MANTRA", 0, "TRK", "PAGE", 0, 0},
      {"RANDOMIZE", "NOTE C3", 0, 0, 1, 0},
      {"FILTER ENV", "NRPN 1:20", 0, 0, 1, 0}},
     5},
    {"FX",
     {{"DELAY TIME", "CC 82", 0, 0, 1, 0},
      {"FEEDBACK", "CC 83", 0, 0, 1, 0},
      {"NEXT TRACK", 0, "FUNC", "UP", 0, 0}},
     3},
};

/* a source at (x, y), right-aligned on `x` when `right`; returns its width. Key chords are key caps. With `measure` it only measures. */
static int md_source(const dk_canvas *c, int x, int y, const md_map *m, int right, int measure)
{
    int w = m->source ? mk_w(c, m->source) : mk_w(c, m->hold) + 6 + mk_w(c, m->press) + 6 + 7;
    if (measure)
        return w;
    if (right)
        x -= w - 1;
    if (m->source) {
        c->text(c, x, y, m->source);
    } else {
        int at = x + mk_cap(c, x, y - 1, m->hold);
        c->text(c, at + 1, y, "+");
        mk_cap(c, at + 7, y - 1, m->press);
    }
    return w;
}

static void md_round_invert(const dk_canvas *c, int x0, int y0, int x1, int y1)
{
    c->invert_rect(c, x0, y0, x1, y1);
    c->invert_rect(c, x0, y0, x0, y0);
    c->invert_rect(c, x1, y0, x1, y0);
    c->invert_rect(c, x0, y1, x0, y1);
    c->invert_rect(c, x1, y1, x1, y1);
}

static void md_scroll(const dk_canvas *c, int group, int at)
{
    dk_sub_canvas bar = dk_canvas_sub(c, 125, 10, 3, 54);
    dk_scrollbar_style s = dk_scrollbar_style_stock_narrow();
    uint32_t offset = 0;
    for (int g = 0; g < group; g++)
        offset += (uint32_t)md_groups[g].count;
    offset += (uint32_t)at;
    s.width = 3;
    dk_scrollbar_draw(&bar.canvas, offset > 9 ? 9 : offset, 3, 12, &s);
}

/* D1: the group, the opened row (source, name, a state), then what comes next with its source where it fits */
static void md_list_d1(const dk_canvas *c, int group, int at, int lamp)
{
    const md_group *g = &md_groups[group];
    const md_map *m = &g->map[at];
    int bottom = m->state ? 39 : 32, y, w;
    c->text(c, 2, 1, g->title);
    w = md_source(c, 4, 11, m, 0, 0);
    if (m->channel > 1 || (m->channel && m->source[0] == 'N')) {
        char ch[12], text[16] = "CH ";
        dk_story_number_text(ch, m->channel);
        memcpy(text + 3, ch, strlen(ch) + 1);
        mk_right(c, 118, 11, text);
    }
    if (lamp)
        c->fill_rect(c, 4 + w + 4, 12, 4 + w + 6, 14, 1);
    c->text_in(c, 4, 17, DK_FONT_LARGE, m->name);
    if (m->state)
        c->text(c, 4, 32, m->state);
    md_round_invert(c, 1, 9, 121, bottom);

    y = bottom + (m->state ? 3 : 4);
    for (int gi = group, i = at + 1; y <= 58 && gi < 3; i++) {
        if (i >= md_groups[gi].count) {
            if (++gi >= 3)
                break;
            y += 2;
            /* a heading only where its first row fits under it */
            if (y + 10 > 56)
                break;
            c->text(c, 2, y, md_groups[gi].title);
            i = -1;
            y += 10;
            continue;
        }
        const md_map *next = &md_groups[gi].map[i];
        c->text(c, 4, y, next->name);
        /* a source that does not fit beside the name is left to the opened row */
        if (4 + mk_w(c, next->name) + 6 + md_source(c, 0, 0, next, 0, 1) <= 120)
            md_source(c, 120, y, next, 1, 0);
        y += 10;
    }
    md_scroll(c, group, at);
}

/* D2: the group, the chosen name, its source; the next name only */
static void md_list_d2(const dk_canvas *c, int group, int at)
{
    const md_group *g = &md_groups[group];
    const md_map *m = &g->map[at];
    c->text(c, 2, 1, g->title);
    c->text_in(c, 4, 15, DK_FONT_LARGE, m->name);
    md_round_invert(c, 1, 12, 121, 31);
    md_source(c, 4, 36, m, 0, 0);
    if (m->state)
        c->text(c, 4, 44, m->state);
    if (at + 1 < g->count)
        c->text(c, 4, 55, g->map[at + 1].name);
    md_scroll(c, group, at);
}

#define MD_LIST(fn, call)                                                                          \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        call;                                                                                      \
    }
MD_LIST(md_s_list_1, md_list_d1(c, 0, 0, 1))
MD_LIST(md_s_list_2, md_list_d2(c, 0, 0))
MD_LIST(md_s_kinds_1, md_list_d1(c, 1, 1, 0))
MD_LIST(md_s_kinds_2, md_list_d2(c, 1, 2))
MD_LIST(md_s_long_1, md_list_d1(c, 0, 2, 0))
MD_LIST(md_s_long_2, md_list_d2(c, 0, 2))
MD_LIST(md_s_missing_1, md_list_d1(c, 1, 0, 0))
MD_LIST(md_s_missing_2, md_list_d2(c, 1, 0))

/* after a moment without input, the one thing a new user cannot guess */
static void md_s_idle(const dk_canvas *c)
{
    md_list_d1(c, 0, 0, 0);
    c->fill_rect(c, 0, 53, 122, 63, 0);
    mk_arrow(c, 47, 55, 1);
    c->text(c, 55, 56, "LEARN");
}

static void md_s_filter(const dk_canvas *c)
{
    static const char *const items[] = {"KEYS", "CC", "NRPN", "NOTE"};
    static const uint8_t checked[] = {1, 1, 1, 0};
    static const char *const names[] = {"CUTOFF", "DECAY", "GRAIN SPRAY AMT", "SHOT START"};
    dk_side_panel_view left = {DK_PANEL_SIDE_LEFT, 1, items, 4, checked, 0, 3};
    dk_side_panel_draw(c, &left, 0);
    c->text(c, 52, 1, "TRACK 1");
    for (int i = 0; i < 4; i++)
        c->text(c, 54, 14 + i * 11, names[i]);
}

/* ---- one mapping: the dial. FROM and TO on encoders A and B, channel on C, saved in on D. RIGHT opens the actions. ---- */
static const dk_cell md_cells[2] = {
    {0, 0, 127, 20, DK_FEEL_STEPPED},
    {0, 0, 127, 110, DK_FEEL_STEPPED},
};
static const dk_story_step md_turn_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 180, 0}, 0},
};
static const dk_story_script md_turn_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = md_cells,
    .cell_count = 2,
    .steps = md_turn_steps,
    .step_count = 2,
};

static void md_cell(const dk_canvas *c, int i, const char *label, const char *value, int turned)
{
    int x = 16 + i * 32;
    mk_center(c, x, 45, label);
    mk_center(c, x, 55, value);
    if (turned)
        md_round_invert(c, x - 15, 43, x + 15, 63);
}

static void md_dial_d1(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    char from[12], to[12];
    dk_story_script_play(&md_turn_script, steps, 0, 0, &state);
    dk_story_number_text(from, state.value[0]);
    dk_story_number_text(to, state.value[1]);
    c->text(c, 2, 1, "T1 CUTOFF");
    mk_dial(c, 26, 24, 15, state.value[0] + 70 * (state.value[1] - state.value[0]) / 127,
            state.value[0], state.value[1], 3);
    mk_large_center(c, 80, 17, "CC 74");
    mk_arrow(c, 123, 21, 1);
    md_cell(c, 0, "FROM", from, state.peeked == 0);
    md_cell(c, 1, "TO", to, state.peeked == 1);
    md_cell(c, 2, "CHAN", "1", 0);
    md_cell(c, 3, "SAVE", "DEVICE", 0);
}

static void md_dial_d2(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    char from[12], to[12];
    dk_story_script_play(&md_turn_script, steps, 0, 0, &state);
    dk_story_number_text(from, state.value[0]);
    dk_story_number_text(to, state.value[1]);
    c->text(c, 2, 1, "T1 CUTOFF");
    mk_dial(c, 64, 30, 18, state.value[0] + 70 * (state.value[1] - state.value[0]) / 127,
            state.value[0], state.value[1], 3);
    mk_center(c, 64, 55, "CC 74");
    mk_arrow(c, 123, 27, 1);
    /* the two ends of the range, only while one of them is turned */
    if (state.peeked >= 0) {
        mk_center(c, 28, 42, from);
        mk_center(c, 100, 42, to);
        if (state.peeked == 0)
            md_round_invert(c, 19, 40, 37, 48);
        else
            md_round_invert(c, 91, 40, 109, 48);
    }
}

MD_LIST(md_s_dial_1, md_dial_d1(c, 0))
MD_LIST(md_s_dial_2, md_dial_d2(c, 0))
MD_LIST(md_s_turn_1, md_dial_d1(c, 2))
MD_LIST(md_s_turn_2, md_dial_d2(c, 2))

static void md_s_panel(const dk_canvas *c)
{
    static const char *const items[] = {"LEARN AGAIN", "RENAME", "DELETE"};
    dk_side_panel_view right = {DK_PANEL_SIDE_RIGHT, 1, items, 3, 0, 0, 0};
    c->text(c, 2, 1, "T1 CUTOFF");
    mk_dial(c, 26, 30, 18, 70, 20, 110, 3);
    mk_center(c, 26, 55, "CC 74");
    dk_side_panel_draw(c, &right, 0);
}

/* ---- learn. The stock page as a picture of ours, at the stock places (header rows 0..9, left column x 0..29, knobs rows 12..63). ---- */
static void md_stock_page(const dk_canvas *c, int touched, const char *value)
{
    static const char *const label[8] = {"ATK", "DEC", "SUS", "REL", "FREQ", "RESO", "TYPE", "ENV"};
    static const int knob[8] = {10, 70, 100, 40, 86, 30, 0, 90};
    c->text(c, 2, 2, "A01");
    md_round_invert(c, 0, 0, 15, 8);
    c->text(c, 21, 2, "FILTER (1/2)");
    md_round_invert(c, 18, 0, 127, 8);
    mk_frame_round(c, 0, 13, 18, 35);
    mk_center(c, 9, 16, "TRK");
    mk_center(c, 9, 26, "1");
    mk_frame_round(c, 4, 40, 10, 55);
    c->fill_rect(c, 6, 45, 8, 53, 1);
    mk_center(c, 8, 58, "LEV");
    for (int i = 0; i < 8; i++) {
        dk_sub_canvas box =
            dk_canvas_sub(c, 21 + (i % 4) * DK_PARAM_CELL_PITCH, 12 + (i / 4) * DK_PARAM_ROW_PITCH,
                          DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell = dk_param_cell_make(label[i], 0, knob[i], 0, 127);
        cell.selected = (uint32_t)(i == touched);
        cell.value_text = value;
        dk_param_cell_draw(&box.canvas, &cell, dk_story_glyph("widget/knob"), 0);
    }
}

static void md_squares(const dk_canvas *c, int x, int y, int step)
{
    for (int i = 0; i < 3; i++) {
        if (i < step)
            c->fill_rect(c, x + i * 7, y, x + i * 7 + 3, y + 3, 1);
        else
            c->frame_rect(c, x + i * 7, y, x + i * 7 + 3, y + 3, 1);
    }
}

static const mk_icon md_turn = {
    {".###.#.", "#...##.", "#..###.", "#..#...", "#.....#", ".#...#.", "..###.."}};

/* the popup: symbol, a few words, the steps. A touch hides it; it is back half a second after the hand rests. */
static void md_popup(const dk_canvas *c, int step, const mk_icon *icon, const char *words)
{
    int w = mk_w(c, words) + 26, x = 64 - w / 2;
    c->fill_rect(c, x - 2, 18, x + w + 1, 46, 0);
    c->frame_rect(c, x - 1, 19, x + w, 45, 1);
    mk_put(c, x + 6, 25, icon, 1);
    c->text(c, x + 18, 25, words);
    md_squares(c, 55, 36, step);
}

static void md_s_learn_1(const dk_canvas *c)
{
    md_stock_page(c, -1, 0);
    md_popup(c, 1, &md_turn, "TURN A KNOB");
}
static void md_s_touched(const dk_canvas *c)
{
    md_stock_page(c, 4, "86");
}
static void md_s_learn_2(const dk_canvas *c)
{
    md_stock_page(c, 4, "86");
    md_popup(c, 2, &mk_cc, "MOVE A CONTROL");
}
static void md_s_learn_3(const dk_canvas *c)
{
    md_stock_page(c, 4, "86");
    md_popup(c, 3, &mk_tick, "FREQ = CC 74");
}
/* the other way: the words take the page's header, which names the page only; no knob is ever covered */
static void md_s_learn_header(const dk_canvas *c)
{
    md_stock_page(c, 4, "86");
    c->fill_rect(c, 0, 0, 127, 10, 0);
    mk_put(c, 2, 1, &mk_cc, 1);
    c->text(c, 13, 1, "MOVE A CONTROL");
    md_squares(c, 108, 3, 2);
    mk_hdots(c, 0, 127, 10, 3);
}

static void md_s_empty(const dk_canvas *c)
{
    mk_dial(c, 39, 17, 11, 90, 30, 100, 2);
    mk_hdots(c, 55, 73, 17, 3);
    mk_controller(c, 77, 10);
    mk_large_center(c, 64, 33, "NO MAPPINGS");
    mk_arrow(c, 47, 55, 1);
    c->text(c, 55, 56, "LEARN");
}

static void md_s_clash(const dk_canvas *c)
{
    c->text(c, 2, 1, "TRACK 1");
    c->text(c, 4, 13, "CC 20");
    mk_right(c, 118, 13, "CH 2");
    c->text_in(c, 4, 20, DK_FONT_LARGE, "SHOT START");
    md_round_invert(c, 1, 10, 121, 35);
    mk_put(c, 2, 41, &mk_warn, 1);
    c->text(c, 14, 42, "ALSO ON FILTER FREQ");
    c->text(c, 14, 52, "THIS ONE WINS");
}

static const dk_story md_stories[] = {
    {"mappings-d01-list", md_s_list_1, 0,
     "D1 list: the group, the chosen mapping opened, what comes next. The small square: a message just came in",
     DK_STORY_SCREEN},
    {"mappings-d02-list-d2", md_s_list_2, 0, "D2 list: the chosen name, its source, the next name",
     DK_STORY_SCREEN},
    {"mappings-d03-kinds", md_s_kinds_1, 0,
     "D1: all four sources (CC, keys, note, NRPN); twelve mappings in three groups, so a scroll bar",
     DK_STORY_SCREEN},
    {"mappings-d04-kinds-d2", md_s_kinds_2, 0, "D2: a key chord as key caps", DK_STORY_SCREEN},
    {"mappings-d05-long", md_s_long_1, 0, "D1: 15 letters with NRPN 127:127 on channel 16",
     DK_STORY_SCREEN},
    {"mappings-d06-long-d2", md_s_long_2, 0, "D2: the same", DK_STORY_SCREEN},
    {"mappings-d07-missing", md_s_missing_1, 0, "D1: the module of this mapping is not loaded",
     DK_STORY_SCREEN},
    {"mappings-d08-missing-d2", md_s_missing_2, 0, "D2: the same", DK_STORY_SCREEN},
    {"mappings-d09-one", md_s_dial_1, 0,
     "D1 one mapping (YES): the dial, the source, encoders A to D. The arrow: RIGHT for actions",
     DK_STORY_SCREEN},
    {"mappings-d10-one-d2", md_s_dial_2, 0, "D2 one mapping: the dial and its source",
     DK_STORY_SCREEN},
    {"mappings-d11-turn", md_s_turn_1, 0, "D1: encoder A turns FROM", DK_STORY_SCREEN},
    {"mappings-d12-turn-d2", md_s_turn_2, 0, "D2: the range numbers show only while turned",
     DK_STORY_SCREEN},
    {"mappings-d13-panel", md_s_panel, 0, "RIGHT: the actions in the side panel", DK_STORY_SCREEN},
    {"mappings-d14-filter", md_s_filter, 0, "LEFT in the list: the source filter", DK_STORY_SCREEN},
    {"mappings-d15-idle", md_s_idle, 0, "after a moment without input: RIGHT learns",
     DK_STORY_SCREEN},
    {"mappings-d16-empty", md_s_empty, 0, "empty", DK_STORY_SCREEN},
    {"mappings-d17-learn-1", md_s_learn_1, 0, "learn 1: a popup over the stock page",
     DK_STORY_SCREEN},
    {"mappings-d18-touched", md_s_touched, 0,
     "a knob is touched: the popup is away until the hand rests half a second", DK_STORY_SCREEN},
    {"mappings-d19-learn-2", md_s_learn_2, 0, "learn 2: the popup is back", DK_STORY_SCREEN},
    {"mappings-d20-learn-3", md_s_learn_3, 0, "learn 3: saved", DK_STORY_SCREEN},
    {"mappings-d21-learn-header", md_s_learn_header, 0,
     "instead of the popup: the words in the header rows; no knob is covered", DK_STORY_SCREEN},
    {"mappings-d22-clash", md_s_clash, 0, "clash: said once, under the mapping", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_mappings_d(unsigned *count)
{
    *count = (unsigned)(sizeof md_stories / sizeof md_stories[0]);
    return md_stories;
}
