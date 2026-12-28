/* PROTOTYPE (lane/mappings-look, never merged). Direction B, "knob wall": the mappings are the knobs themselves. One page per track of the mapped knobs, live,
   each with its range as an arc; selecting a cell shows its source (the stock value peek). One mapping is a big dial; learn is a stepper on the left edge. */
#include <dk/ui/widgets/dotted_frame.h>
#include "mappings-look/kit.h"

enum { MB_TABS = 6 };
static const char *const mb_tab[MB_TABS] = {"T1", "T2", "T3", "T4", "FX", "KEYS"};

/* the track tabs: the open one lit, a dot under each that holds a mapping */
static void mb_tabs(const dk_canvas *c, int open, uint32_t mapped)
{
    int x = 9;
    for (int i = 0; i < MB_TABS; i++) {
        int w = mk_w(c, mb_tab[i]) + 6;
        if (i == open) {
            mk_badge(c, x + 1, 0, mb_tab[i]);
        } else {
            c->text(c, x + 3, 0, mb_tab[i]);
        }
        if (mapped >> i & 1u)
            c->fill_rect(c, x + w / 2 - 1, 8, x + w / 2, 8, 1);
        x += w + 3;
    }
    mk_arrow(c, 0, 0, 0);
    mk_arrow(c, 124, 0, 1);
}

typedef struct mb_knob {
    const char *name, *source;
    int value, from, to, live;
} mb_knob;

static const mb_knob mb_t1[8] = {
    {"FREQ", "CC74", 70, 20, 110, 1}, {"DEC", "CC75", 40, 0, 127, 0},
    {"RES", "CC71", 30, 0, 80, 0},    {"ENV", "NRPN", 90, 64, 127, 0},
    {"VOL", "CC7", 100, 0, 110, 0},   {0, 0, 0, 0, 0, 0},
    {"PAN", "CC10", 64, 0, 127, 0},   {0, 0, 0, 0, 0, 0},
};
static const mb_knob mb_t4[8] = {
    {"STRT", "CC20!", 12, 0, 64, 0},
    {"END", "CC21", 127, 64, 127, 0},
    {0, 0, 0, 0, 0, 0},
    {0, 0, 0, 0, 0, 0},
    {0, 0, 0, 0, 0, 0},
    {0, 0, 0, 0, 0, 0},
    {0, 0, 0, 0, 0, 0},
    {0, 0, 0, 0, 0, 0},
};

static void mb_picture(const dk_canvas *c, const void *arg)
{
    const mb_knob *k = (const mb_knob *)arg;
    mk_dial(c, (int)c->width / 2, 8, 8, k->value, k->from, k->to, 3);
}

/* the wall of a track: `sel` is inverted and names its source */
static void mb_wall(const dk_canvas *c, const mb_knob *knob, int sel)
{
    for (int i = 0; i < 8; i++) {
        int x = 13 + (i % 4) * DK_PARAM_CELL_PITCH, y = 10 + (i / 4) * DK_PARAM_ROW_PITCH;
        dk_sub_canvas box = dk_canvas_sub(c, x, y, DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell =
            dk_param_cell_make(knob && knob[i].name ? knob[i].name : 0, 0, 0, 0, 127);
        if (!knob || !knob[i].name) {
            cell.state = DK_CELL_EMPTY;
            dk_param_cell_draw(&box.canvas, &cell, 0, 0);
            continue;
        }
        cell.selected = i == sel;
        cell.value_text = knob[i].source;
        dk_param_cell_draw_picture(&box.canvas, &cell, mb_picture, &knob[i], 0, 0);
        if (knob[i].live) {
            /* the lamp: this mapping just received a message */
            c->fill_rect(c, x + 22, y, x + 24, y + 2, i != sel);
        }
    }
}

/* encoders turn the knobs; the turned one is the selection */
static const dk_cell mb_cells[8] = {
    {0, 0, 127, 70, DK_FEEL_STEPPED},  {0, 0, 127, 40, DK_FEEL_STEPPED},
    {0, 0, 127, 30, DK_FEEL_STEPPED},  {0, 0, 127, 90, DK_FEEL_STEPPED},
    {0, 0, 127, 100, DK_FEEL_STEPPED}, {0, 0, 127, 0, DK_FEEL_STEPPED},
    {0, 0, 127, 64, DK_FEEL_STEPPED},  {0, 0, 127, 0, DK_FEEL_STEPPED},
};
static const dk_story_step mb_turn_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 2, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 2, 0, 180, 0}, 0},
};
static const dk_story_script mb_turn_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = mb_cells,
    .cell_count = 8,
    .steps = mb_turn_steps,
    .step_count = 2,
};

static void mb_list_at(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    mb_knob knob[8];
    int sel;
    dk_story_script_play(&mb_turn_script, steps, 0, 0, &state);
    sel = state.peeked >= 0 ? state.peeked : 0;
    for (int i = 0; i < 8; i++) {
        knob[i] = mb_t1[i];
        if (knob[i].name)
            knob[i].value = state.value[i];
    }
    mb_tabs(c, 0, 0x3bu);
    mb_wall(c, knob, sel);
}
static void mb_list_1(const dk_canvas *c)
{
    mb_list_at(c, 0);
}
static void mb_list_2(const dk_canvas *c)
{
    mb_list_at(c, 2);
}

/* the KEYS tab: chords as key caps, what they do beside them */
static void mb_chord(const dk_canvas *c, int y, const char *hold, const char *press,
                     const char *what, int selected)
{
    int x = 2;
    x += mk_cap(c, x, y, hold);
    c->text(c, x + 2, y + 1, "+");
    x += 8;
    x += mk_cap(c, x, y, press);
    c->text(c, 58, y + 1, what);
    if (selected)
        c->invert_rect(c, 55, y, 127, y + 8);
}

static void mb_keys(const dk_canvas *c)
{
    mb_tabs(c, 5, 0x3bu);
    mb_chord(c, 12, "TRK", "PAGE", "NEXT MANTRA", 1);
    mb_chord(c, 24, "FUNC", "UP", "NEXT TRACK", 0);
    mb_chord(c, 36, "FUNC", "DN", "PREV TRACK", 0);
    mk_put(c, 3, 49, &mk_note, 1);
    c->text(c, 12, 49, "NOTE C3");
    c->text(c, 58, 49, "RANDOMIZE");
}

/* ---- one mapping: the dial, its source, and the four encoders under it ---- */
static const dk_cell mb_one_cells[4] = {
    {0, 0, 127, 20, DK_FEEL_STEPPED},
    {0, 0, 127, 110, DK_FEEL_STEPPED},
    {0, 1, 16, 1, DK_FEEL_STEPPED},
    {0, 0, 1, 0, DK_FEEL_STEPPED},
};
static const dk_story_step mb_one_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 180, 0}, 0},
};
static const dk_story_script mb_one_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = mb_one_cells,
    .cell_count = 4,
    .steps = mb_one_steps,
    .step_count = 2,
};

static void mb_field(const dk_canvas *c, int i, const char *label, const char *value, int turned)
{
    int x = i * 32;
    mk_center(c, x + 16, 46, label);
    mk_center(c, x + 16, 55, value);
    if (i)
        mk_vdots(c, x, 47, 63, 2);
    if (turned)
        c->invert_rect(c, x + 2, 46, x + 30, 63);
}

static void mb_one_at(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    char from[12], to[12];
    int value;
    dk_story_script_play(&mb_one_script, steps, 0, 0, &state);
    dk_story_number_text(from, state.value[0]);
    dk_story_number_text(to, state.value[1]);
    value = state.value[0] + 70 * (state.value[1] - state.value[0]) / 127;
    mk_title(c, "T1 FILTER FREQ");
    mk_dial(c, 22, 27, 17, value, state.value[0], state.value[1], 4);
    mk_put(c, 49, 14, &mk_cc, 1);
    c->text_in(c, 60, 11, DK_FONT_LARGE, "CC 74");
    c->text(c, 49, 35, "NOW");
    {
        char now[12];
        dk_story_number_text(now, value);
        c->text_in(c, 70, 27, DK_FONT_LARGE, now);
    }
    mk_hdots(c, 0, 127, 44, 2);
    mb_field(c, 0, "FROM", from, state.peeked == 0);
    mb_field(c, 1, "TO", to, state.peeked == 1);
    mb_field(c, 2, "CHAN", "1", state.peeked == 2);
    mb_field(c, 3, "SAVE", "DEV", state.peeked == 3);
}
static void mb_one_1(const dk_canvas *c)
{
    mb_one_at(c, 0);
}
static void mb_one_2(const dk_canvas *c)
{
    mb_one_at(c, 2);
}

/* ---- learn: the stock page's left margin carries three steps: knob, controller, done ---- */
static const mk_icon mb_turn = {
    {".###.#.", "#...##.", "#..###.", "#..#...", "#.....#", ".#...#.", "..###.."}};

static void mb_step(const dk_canvas *c, int i, int now, const mk_icon *icon)
{
    int y = 1 + i * 18;
    if (i > now) {
        /* a step still to come: the stock dotted outline, no picture */
        dk_dotted_frame_draw(c, 4, y, 15, 13);
    } else {
        mk_frame_round(c, 4, y, 18, y + 12);
        mk_put(c, 8, y + 3, i < now ? &mk_tick : icon, 1);
        if (i == now)
            c->invert_rect(c, 5, y + 1, 17, y + 11);
    }
    if (i < 2)
        mk_vdots(c, 11, y + 14, y + 16, 2);
}

static void mb_learn(const dk_canvas *c, int now)
{
    mk_stock_page(c, now ? 4 : -1, "86");
    c->fill_rect(c, 0, 0, 20, 63, 0);
    mk_vdots(c, 20, 0, 63, 2);
    mb_step(c, 0, now, &mb_turn);
    mb_step(c, 1, now, &mk_cc);
    mb_step(c, 2, now, &mk_tick);
    if (now < 2) {
        mk_badge(c, 4, 56, "NO");
    } else {
        c->text(c, 0, 56, "CC74");
    }
}
static void mb_learn_1(const dk_canvas *c)
{
    mb_learn(c, 0);
}
static void mb_learn_2(const dk_canvas *c)
{
    mb_learn(c, 1);
}
static void mb_learn_3(const dk_canvas *c)
{
    mb_learn(c, 3);
}

static void mb_empty(const dk_canvas *c)
{
    mb_tabs(c, 0, 0);
    mb_wall(c, 0, -1);
    c->fill_rect(c, 17, 17, 110, 55, 0);
    mk_frame_round(c, 19, 19, 108, 53);
    mk_center(c, 64, 23, "NOTHING MAPPED");
    mk_center(c, 64, 32, "ON TRACK 1");
    mk_arrow(c, 42, 43, 1);
    c->text(c, 49, 43, "LEARN");
}

static void mb_clash(const dk_canvas *c)
{
    mb_tabs(c, 3, 0x3bu);
    mb_wall(c, mb_t4, 0);
    c->fill_rect(c, 0, 36, 127, 63, 0);
    mk_frame_round(c, 0, 37, 127, 63);
    mk_put(c, 4, 41, &mk_warn, 1);
    c->text(c, 16, 40, "CC20 ALSO: T1 FREQ");
    c->text(c, 16, 48, "YOURS WINS HERE");
    mk_badge(c, 16, 55, "FUNC+NO");
    c->text(c, 58, 55, "DELETE");
}

static const dk_story mb_stories[] = {
    {"mappings-b1-list", mb_list_1, 0,
     "B list: the mapped knobs of one track, live, with their ranges; LEFT and RIGHT change track",
     DK_STORY_SCREEN},
    {"mappings-b2-list-turn", mb_list_2, 0,
     "B list: turn encoder C: the knob moves and its source shows", DK_STORY_SCREEN},
    {"mappings-b3-keys", mb_keys, 0, "B list: the KEYS tab draws chords as key caps",
     DK_STORY_SCREEN},
    {"mappings-b4-one", mb_one_1, 0,
     "B one mapping (push the encoder): the dial, the source, four encoders", DK_STORY_SCREEN},
    {"mappings-b5-one-turn", mb_one_2, 0,
     "B one mapping: encoder A turned, FROM and the arc change", DK_STORY_SCREEN},
    {"mappings-b6-learn-1", mb_learn_1, 0, "B learn 1: three steps in the left margin; turn a knob",
     DK_STORY_SCREEN},
    {"mappings-b7-learn-2", mb_learn_2, 0, "B learn 2: knob ticked; move the controller",
     DK_STORY_SCREEN},
    {"mappings-b8-learn-3", mb_learn_3, 0, "B learn 3: all ticked, the source under them",
     DK_STORY_SCREEN},
    {"mappings-b9-empty", mb_empty, 0, "B empty: the wall is there, waiting", DK_STORY_SCREEN},
    {"mappings-b10-clash", mb_clash, 0,
     "B clash: the knob names its source with a ! mark, explained under it", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_mappings_b(unsigned *count)
{
    *count = (unsigned)(sizeof mb_stories / sizeof mb_stories[0]);
    return mb_stories;
}
