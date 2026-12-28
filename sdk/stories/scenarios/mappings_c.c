/* PROTOTYPE (lane/mappings-look, never merged). Direction C, "patch bay": a mapping is a cable from a source to a target. The list shows the cables (solid yours,
   dotted not loaded, broken clash), one mapping is the transfer curve, learn plugs the cable in on the top edge. */
#include <dk/ui/widgets/dotted_frame.h>
#include "mappings-look/kit.h"

typedef enum mc_wire { MC_SOLID, MC_DOTTED, MC_BROKEN } mc_wire;

typedef struct mc_row {
    const char *source, *target;
    const mk_icon *icon;
    mc_wire wire;
    int pulse; /* a message on its way: the column of the bead, 0 none */
} mc_row;

/* a plug: the source in a box with its kind */
static void mc_plug(const dk_canvas *c, int y, const mk_icon *icon, const char *text, int lit)
{
    mk_frame_round(c, 0, y, 48, y + 8);
    mk_put(c, 3, y + 1, icon, 1);
    c->text(c, 12, y + 1, text);
    if (lit)
        c->invert_rect(c, 1, y + 1, 47, y + 7);
}

static void mc_socket(const dk_canvas *c, int x, int y)
{
    mk_frame_round(c, x, y - 2, x + 4, y + 2);
}

static void mc_cable(const dk_canvas *c, int x0, int x1, int y, mc_wire wire, int pulse)
{
    if (wire == MC_SOLID) {
        c->fill_rect(c, x0, y, x1, y, 1);
    } else if (wire == MC_DOTTED) {
        mk_hdots(c, x0, x1, y, 3);
    } else {
        int mid = (x0 + x1) / 2;
        c->fill_rect(c, x0, y, mid - 4, y, 1);
        c->fill_rect(c, mid + 4, y, x1, y, 1);
        mk_line(c, mid - 2, y - 2, mid + 2, y + 2);
        mk_line(c, mid - 2, y + 2, mid + 2, y - 2);
    }
    if (pulse)
        c->fill_rect(c, x0 + pulse, y - 1, x0 + pulse + 2, y + 1, 1);
}

static void mc_patch(const dk_canvas *c, int y, const mc_row *r, int selected)
{
    mc_plug(c, y, r->icon, r->source, selected);
    mc_cable(c, 49, 58, y + 4, r->wire, r->pulse);
    c->text(c, 62, y + 1, r->target);
    if (selected) {
        c->invert_rect(c, 60, y, 127, y + 8);
        /* the selected cable is thick */
        if (r->wire == MC_SOLID)
            c->fill_rect(c, 49, y + 3, 59, y + 5, 1);
    }
}

static const mc_row mc_rows[] = {
    {"CC74", "T1 CUTOFF", &mk_cc, MC_SOLID, 3},   {"CC75", "T1 DECAY", &mk_cc, MC_SOLID, 0},
    {"CC20", "T4 START", &mk_cc, MC_BROKEN, 0},   {"CC21", "T2 PLUCK", &mk_cc, MC_DOTTED, 0},
    {"TRK+PG", "MANTRA >", &mk_key, MC_SOLID, 0}, {"C3", "RANDOMIZE", &mk_note, MC_SOLID, 0},
};

/* four cables a screen, the window from `top` */
static void mc_bay(const dk_canvas *c, int sel)
{
    int top = sel > 2 ? sel - 2 : 0;
    dk_sub_canvas bar;
    for (int i = 0; i < 4; i++) {
        dk_sub_canvas row = dk_canvas_sub(c, 0, 9 + i * 11, 121, 9);
        mc_patch(&row.canvas, 0, &mc_rows[top + i], top + i == sel);
    }
    bar = dk_canvas_sub(c, 123, 9, 5, 46);
    dk_scrollbar_draw(&bar.canvas, (uint32_t)top, 4, 6, 0);
}

static const dk_story_entry mc_entries[6] = {{"a", "A"}, {"b", "B"}, {"c", "C"},
                                             {"d", "D"}, {"e", "E"}, {"f", "F"}};
static const dk_story_step mc_move_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_RELEASE, 0, 0}, 0},
};
static const dk_story_script mc_move_script = {
    .component = DK_SCRIPT_LIST,
    .entries = mc_entries,
    .entry_count = 6,
    .steps = mc_move_steps,
    .step_count = 2,
};

static void mc_list_at(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    dk_story_script_play(&mc_move_script, steps, 0, 0, &state);
    mk_title(c, "PATCH BAY");
    mc_bay(c, (int)state.selected);
    mk_hints(c, "<", "FILTER", "YES", "OPEN", ">", "LEARN");
}
static void mc_list_1(const dk_canvas *c)
{
    mc_list_at(c, 0);
}
static void mc_list_2(const dk_canvas *c)
{
    mc_list_at(c, 2);
}

/* ---- one mapping: the transfer curve. x is the controller 0..127, y the knob 0..127; FROM and TO are the two ends. ---- */
static const dk_cell mc_cells[2] = {
    {0, 0, 127, 20, DK_FEEL_STEPPED},
    {0, 0, 127, 110, DK_FEEL_STEPPED},
};
static const dk_story_step mc_turn_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 600, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, -8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, -540, 0}, 0},
};
static const dk_story_script mc_turn_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = mc_cells,
    .cell_count = 2,
    .steps = mc_turn_steps,
    .step_count = 4,
};

enum { MC_GX = 4, MC_GY = 11, MC_GW = 58, MC_GH = 50 };

static int mc_ky(int knob)
{
    return MC_GY + MC_GH - 1 - knob * (MC_GH - 1) / 127;
}

static void mc_value_row(const dk_canvas *c, int y, const char *key, const char *label,
                         const char *value, int turned)
{
    mk_badge(c, 68, y, key);
    c->text(c, 78, y, label);
    mk_right(c, 125, y, value);
    if (turned)
        c->invert_rect(c, 76, y, 127, y + 6);
}

static void mc_one_at(const dk_canvas *c, uint32_t steps)
{
    dk_story_state state;
    char from[12], to[12];
    int a, b, in = 70, x, y;
    dk_story_script_play(&mc_turn_script, steps, 0, 0, &state);
    a = state.value[0];
    b = state.value[1];
    dk_story_number_text(from, a);
    dk_story_number_text(to, b);
    mk_title(c, "CC74 > T1 CUTOFF");
    /* the axes */
    c->fill_rect(c, MC_GX - 2, MC_GY, MC_GX - 2, MC_GY + MC_GH, 1);
    c->fill_rect(c, MC_GX - 2, MC_GY + MC_GH, MC_GX + MC_GW, MC_GY + MC_GH, 1);
    mk_hdots(c, MC_GX, MC_GX + MC_GW, mc_ky(a), 3);
    mk_hdots(c, MC_GX, MC_GX + MC_GW, mc_ky(b), 3);
    mk_line(c, MC_GX, mc_ky(a), MC_GX + MC_GW - 1, mc_ky(b));
    mk_line(c, MC_GX, mc_ky(a) - 1, MC_GX + MC_GW - 1, mc_ky(b) - 1);
    c->fill_rect(c, MC_GX, mc_ky(a) - 2, MC_GX + 3, mc_ky(a) + 1, 1);
    c->fill_rect(c, MC_GX + MC_GW - 4, mc_ky(b) - 2, MC_GX + MC_GW - 1, mc_ky(b) + 1, 1);
    /* the message now: where the controller stands and what the knob gets */
    x = MC_GX + in * (MC_GW - 1) / 127;
    y = mc_ky(a + in * (b - a) / 127);
    mk_vdots(c, x, y, MC_GY + MC_GH - 1, 2);
    c->fill_rect(c, x - 3, y - 3, x + 3, y + 3, 0);
    c->frame_rect(c, x - 3, y - 3, x + 3, y + 3, 1);
    c->fill_rect(c, x - 1, y - 1, x + 1, y + 1, 1);

    mc_value_row(c, 12, "A", "FROM", from, state.peeked == 0);
    mc_value_row(c, 22, "B", "TO", to, state.peeked == 1);
    mc_value_row(c, 32, "C", "CHAN", "1", 0);
    mc_value_row(c, 42, "D", "SAVE", "DEV", 0);
    mk_badge(c, 68, 55, "YES");
    c->text(c, 87, 55, "REPATCH");
}
static void mc_one_1(const dk_canvas *c)
{
    mc_one_at(c, 0);
}
static void mc_one_2(const dk_canvas *c)
{
    mc_one_at(c, 4);
}

/* ---- learn: a cable is plugged in on the top edge of the stock page ---- */
static void mc_learn(const dk_canvas *c, int step)
{
    mk_stock_page(c, step > 1 ? 4 : -1, "86");
    c->fill_rect(c, 0, 0, 127, 10, 0);
    mk_hdots(c, 0, 127, 10, 2);
    if (step == 1) {
        dk_dotted_frame_draw(c, 0, 0, 37, 9);
        c->text(c, 16, 1, "?");
        mc_cable(c, 39, 47, 4, MC_DOTTED, 0);
        c->text(c, 52, 1, "TURN A KNOB");
    } else if (step == 2) {
        dk_dotted_frame_draw(c, 0, 0, 37, 9);
        c->text(c, 4, 1, "MOVE");
        mc_cable(c, 38, 66, 4, MC_DOTTED, 0);
        mc_socket(c, 67, 4);
        c->text(c, 76, 1, "FREQ");
        c->invert_rect(c, 74, 0, 97, 8);
    } else {
        mc_plug(c, 0, &mk_cc, "CC74", 1);
        mc_cable(c, 49, 66, 4, MC_SOLID, 8);
        mc_socket(c, 67, 4);
        c->text(c, 76, 1, "FREQ");
        c->invert_rect(c, 74, 0, 97, 8);
        mk_put(c, 104, 1, &mk_tick, 1);
    }
}
static void mc_learn_1(const dk_canvas *c)
{
    mc_learn(c, 1);
}
static void mc_learn_2(const dk_canvas *c)
{
    mc_learn(c, 2);
}
static void mc_learn_3(const dk_canvas *c)
{
    mc_learn(c, 3);
}

static void mc_empty(const dk_canvas *c)
{
    mk_title(c, "PATCH BAY");
    /* two loose ends */
    mk_controller(c, 6, 17);
    c->fill_rect(c, 33, 24, 48, 24, 1);
    c->fill_rect(c, 49, 22, 52, 26, 1);
    c->fill_rect(c, 53, 23, 55, 23, 1);
    c->fill_rect(c, 53, 25, 55, 25, 1);
    mk_frame_round(c, 70, 21, 76, 27);
    c->fill_rect(c, 77, 24, 95, 24, 1);
    mk_dial(c, 108, 24, 11, 64, 0, 127, 2);
    mk_large_center(c, 64, 35, "UNPLUGGED");
    mk_hints(c, ">", "PATCH A KNOB", 0, 0, 0, 0);
}

static void mc_clash(const dk_canvas *c)
{
    mk_title(c, "CC20 IS PATCHED TWICE");
    mc_plug(c, 20, &mk_cc, "CC20", 0);
    mk_line(c, 49, 25, 58, 25);
    mk_line(c, 58, 14, 58, 36);
    mc_cable(c, 58, 66, 14, MC_SOLID, 0);
    mc_cable(c, 58, 66, 36, MC_BROKEN, 0);
    c->text(c, 70, 12, "T4 START");
    c->invert_rect(c, 68, 10, 112, 18);
    c->text(c, 70, 34, "T1 FREQ");
    c->text(c, 70, 20, "YOURS");
    mk_put(c, 100, 19, &mk_tick, 1);
    c->text(c, 70, 42, "DEFAULT, OFF");
    mk_hints(c, "NO", "BACK", "FUNC+NO", "UNPLUG", 0, 0);
}

static const dk_story mc_stories[] = {
    {"mappings-c1-list", mc_list_1, 0,
     "C list: source, cable, target; a bead runs on a live cable; broken is a clash, dotted not loaded",
     DK_STORY_SCREEN},
    {"mappings-c2-list-down", mc_list_2, 0, "C list: DOWN selects the next cable", DK_STORY_SCREEN},
    {"mappings-c3-one", mc_one_1, 0,
     "C one mapping (YES): the transfer curve with the live point; four encoders", DK_STORY_SCREEN},
    {"mappings-c4-one-turn", mc_one_2, 0,
     "C one mapping: A up and B down past each other invert it, and the curve shows it",
     DK_STORY_SCREEN},
    {"mappings-c5-learn-1", mc_learn_1, 0, "C learn 1: an empty cable on the top edge; turn a knob",
     DK_STORY_SCREEN},
    {"mappings-c6-learn-2", mc_learn_2, 0,
     "C learn 2: the knob end is plugged; move the controller", DK_STORY_SCREEN},
    {"mappings-c7-learn-3", mc_learn_3, 0, "C learn 3: both ends plugged, saved", DK_STORY_SCREEN},
    {"mappings-c8-empty", mc_empty, 0, "C empty: two loose ends", DK_STORY_SCREEN},
    {"mappings-c9-clash", mc_clash, 0,
     "C clash: one plug, two knobs; the winner is lit, the other cable is cut", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_mappings_c(unsigned *count)
{
    *count = (unsigned)(sizeof mc_stories / sizeof mc_stories[0]);
    return mc_stories;
}
