/* PROTOTYPE (lane/mappings-look, never merged): the screens of the mappings as the reference for the build. One function per state; the drawing is in
   mappings-look/screens.h. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"
#include "mappings-look/mapping_screens.h"
#include "mappings-look/open_list.h"

/* mappings of CC, NRPN and notes only */
static const open_list_row md_t1[] = {
    {"CUTOFF", "CC 74", 0, 0, "CHAN 1", 0, 0},
    {"DECAY", "CC 75", 0, 0, "CHAN 1", 0, 0},
    {"GRAIN SPRAY AMT", "NRPN 127:127", 0, 0, "CHAN 16", 0, 0},
    {"SHOT START", "CC 20", 0, 0, "CHAN 2", "REPLACES FILTER FREQ", 0},
};
static const open_list_row md_t2[] = {
    {"PLUCK DECAY", "CC 21", 0, 0, "CHAN 1", "MODULE NOT LOADED", 0},
    {"FILTER PAN", "CC 10", 0, 0, "CHAN 1", "MODULE DEFAULT", 0},
    {"FILTER ENV", "NRPN 1:20", 0, 0, "CHAN 1", 0, 0},
};
static const open_list_row md_fx[] = {
    {"DELAY TIME", "CC 82", 0, 0, "CHAN 1", "THIS PROJECT", 0},
    {"FEEDBACK", "CC 83", 0, 0, "CHAN 1", "THIS PROJECT", 0},
    {"REVERB MIX", "CC 91", 0, 0, "CHAN 1", 0, 0},
};
/* actions are grouped under their module */
static const open_list_row md_mapped_actions[] = {
    {"RANDOM MANTRA", "NOTE C3", 0, 0, "CHAN 1", 0, 0}};
static const open_list_group md_groups[4] = {{"TRACK 1", md_t1, 4},
                                             {"TRACK 2", md_t2, 3},
                                             {"FX", md_fx, 3},
                                             {"MANTRA PLAYER", md_mapped_actions, 1}};

static void md_show(const dk_canvas *c, int group, int at)
{
    const open_list v = {md_groups, 4, group, at, 0, 0, 0, 0, 0, 0};
    open_list_draw(c, &v);
}

#define MD_STORY(fn, call)                                                                         \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        call;                                                                                      \
    }
MD_STORY(md_s_list, md_show(c, 0, 0))
MD_STORY(md_s_sources, md_show(c, 3, 0))
MD_STORY(md_s_long, md_show(c, 0, 2))
MD_STORY(md_s_clash, md_show(c, 0, 3))
MD_STORY(md_s_missing, md_show(c, 1, 0))
MD_STORY(md_s_default, md_show(c, 1, 1))
MD_STORY(md_s_project, md_show(c, 2, 0))
MD_STORY(md_s_empty, md_empty(c))

static void md_s_signal(const dk_canvas *c)
{
    const open_list v = {md_groups, 4, 0, 0, 0, 0, 0, 1, 0, 0};
    open_list_draw(c, &v);
}

/* ---- the actions a user can learn, grouped by module; SHOT has none, so it is not listed ---- */
static const open_list_row md_mantra[] = {
    {"NEXT MANTRA", 0, 0, 0, 0, 0, 0},
    {"PREV MANTRA", 0, 0, 0, 0, 0, 0},
    {"RANDOM MANTRA", "NOTE C3", 0, 0, "CHAN 1", 0, 0},
};
static const open_list_row md_track[] = {
    {"NEXT TRACK", "CC 102", 0, 0, "CHAN 1", 0, 0},
    {"PREV TRACK", "CC 103", 0, 0, "CHAN 1", 0, 0},
};
static const open_list_group md_actions[2] = {{"MANTRA PLAYER", md_mantra, 3},
                                              {"TRACK MANAGER", md_track, 2}};
static void md_actions_at(const dk_canvas *c, int at)
{
    const open_list v = {md_actions, 2, 0, at, 0, 0, 0, 0, 0, 0};
    open_list_draw(c, &v);
}
MD_STORY(md_s_actions, md_actions_at(c, 0))
MD_STORY(md_s_actions_next, md_actions_at(c, 2))
MD_STORY(md_s_no_actions, empty_text(c, "NO ACTIONS"))

/* LEFT: the filter, at one moment of the long name's scroll */
static void md_s_filter(const dk_canvas *c)
{
    static const char *const items[] = {"ALL", "TRACK 1", "TRACK 2", "FX", "MANTRA PLAYER"};
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_scroll_text_follow(&scroll, md_t1[2].name);
    scroll.offset = 4;
    open_list_filter_draw(c, items, 5, 1, &md_groups[0], 2, &scroll);
}
static void md_s_only(const dk_canvas *c)
{
    const open_list v = {md_groups, 1, 0, 0, 0, 0, 0, 0, 1, 0};
    open_list_draw(c, &v);
}

/* RIGHT in the list: what to learn */
static void md_s_learn_menu(const dk_canvas *c)
{
    static const char *const items[] = {"LEARN KNOB", "LEARN ACTION"};
    dk_side_panel_view right = {DK_PANEL_SIDE_RIGHT, 1, items, 2, 0, 0, 0};
    md_show(c, 0, 0);
    dk_side_panel_draw(c, &right, 0);
}

static void md_s_idle(const dk_canvas *c)
{
    md_show(c, 0, 0);
    open_list_hint(c, "LEARN");
}

/* ---- one mapping ---- */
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

static void md_one_at(const dk_canvas *c, uint32_t steps, const char *project)
{
    dk_story_state state;
    char from[12], to[12];
    md_one page = {"T1 CUTOFF", "CC 74", from, to, "1", project, 0, 0, 0, -1};
    dk_story_script_play(&md_turn_script, steps, 0, 0, &state);
    dk_story_number_text(from, state.value[0]);
    dk_story_number_text(to, state.value[1]);
    page.low = state.value[0];
    page.high = state.value[1];
    page.value = page.low + 70 * (page.high - page.low) / 127;
    page.turned = state.peeked;
    md_dial_page(c, &page);
}
MD_STORY(md_s_one, md_one_at(c, 0, "EVERY"))
MD_STORY(md_s_turn, md_one_at(c, 2, "THIS"))

/* the target is an action: no dial */
static void md_s_one_action(const dk_canvas *c)
{
    const md_one page = {"RANDOM MANTRA", "NOTE C3", 0, 0, "1", "EVERY", 0, 0, 0, -1};
    md_dial_page(c, &page);
}

static void md_s_menu(const dk_canvas *c)
{
    static const char *const items[] = {"LEARN AGAIN", "RENAME", "DELETE"};
    dk_side_panel_view right = {DK_PANEL_SIDE_RIGHT, 1, items, 3, 0, 0, 0};
    c->text(c, 2, 1, "T1 CUTOFF");
    mk_dial(c, 26, 32, 18, 70, 20, 110);
    mk_center(c, 26, 55, "CC 74");
    dk_side_panel_draw(c, &right, 0);
}

/* ---- the stock parameter page as a picture of ours, at the stock places (header rows 0..9, left column, knobs from row 12; the second row one row higher than stock, so that its label reads on the sheet) ---- */
typedef struct md_page {
    const char *title;
    const char *label[8];
    int knob[8];
} md_page;
static const md_page md_filter_page = {"FILTER (1/2)",
                                       {"ATK", "DEC", "SUS", "REL", "FREQ", "RESO", "TYPE", "ENV"},
                                       {10, 70, 100, 40, 86, 30, 0, 90}};
static const md_page md_amp_page = {"AMPLITUDE",
                                    {"ATK", "HOLD", "DEC", "OVR", "DEL", "REV", "PAN", "VOL"},
                                    {0, 127, 50, 0, 20, 40, 64, 100}};

static void md_stock_page(const dk_canvas *c, const md_page *page, int touched, const char *value)
{
    c->text(c, 2, 2, "A01");
    mk_round_invert(c, 0, 0, 15, 8);
    c->text(c, 21, 2, page->title);
    mk_round_invert(c, 18, 0, 127, 8);
    c->frame_rect(c, 0, 13, 18, 35, 1);
    mk_center(c, 9, 16, "TRK");
    mk_center(c, 9, 26, "1");
    c->frame_rect(c, 4, 40, 10, 55, 1);
    c->fill_rect(c, 6, 45, 8, 53, 1);
    mk_center(c, 8, 58, "LEV");
    for (int i = 0; i < 8; i++) {
        dk_sub_canvas box =
            dk_canvas_sub(c, 21 + (i % 4) * DK_PARAM_CELL_PITCH,
                          12 + (i / 4) * (DK_PARAM_ROW_PITCH - 1), DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell = dk_param_cell_make(page->label[i], 0, page->knob[i], 0, 127);
        cell.selected = (uint32_t)(i == touched);
        cell.value_text = value;
        dk_param_cell_draw(&box.canvas, &cell, dk_story_glyph("widget/knob"), 0);
    }
}

static void md_learn_on(const dk_canvas *c, int touched, const uint16_t *icon, const char *words,
                        int step)
{
    md_stock_page(c, &md_filter_page, touched, "86");
    step_header_draw(c, icon, words, step, 1);
}
MD_STORY(md_s_learn_1, md_learn_on(c, -1, mk_turn, "TURN A KNOB", 1))
MD_STORY(md_s_learn_page, md_stock_page(c, &md_amp_page, -1, 0))
MD_STORY(md_s_learn_2, md_learn_on(c, 4, mk_cc, "MOVE A CONTROL", 2))
MD_STORY(md_s_learn_saved, md_learn_on(c, 4, mk_tick, "CC 74 SAVED", 3))
MD_STORY(md_s_action_1, md_learn_on(c, -1, 0, "NEXT MANTRA", 2))
MD_STORY(md_s_action_2, md_learn_on(c, -1, mk_cc, "MOVE A CONTROL", 2))
MD_STORY(md_s_action_saved, md_learn_on(c, -1, mk_tick, "CC 80 SAVED", 3))
MD_STORY(md_s_full, md_learn_on(c, -1, mk_warn, "LIST FULL", 0))
MD_STORY(md_s_learn_end, md_learn_on(c, -1, 0, "NO: CANCEL", 1))

static const dk_story md_stories[] = {
    {"mappings-list", md_s_list, 0,
     "the list: the group, the chosen mapping opened, what comes next", DK_STORY_SCREEN},
    {"mappings-list-signal", md_s_signal, 0,
     "a message just came in for the chosen mapping: the small square", DK_STORY_SCREEN},
    {"mappings-list-sources", md_s_sources, 0,
     "a note source; an action is listed under its module", DK_STORY_SCREEN},
    {"mappings-list-long", md_s_long, 0, "a name of 15 letters with NRPN 127:127 on channel 16",
     DK_STORY_SCREEN},
    {"mappings-list-clash", md_s_clash, 0, "the control did something else before",
     DK_STORY_SCREEN},
    {"mappings-list-missing", md_s_missing, 0, "the module is not loaded", DK_STORY_SCREEN},
    {"mappings-list-default", md_s_default, 0, "a module's default that the user did not change",
     DK_STORY_SCREEN},
    {"mappings-list-project", md_s_project, 0, "a mapping of the project", DK_STORY_SCREEN},
    {"mappings-list-idle", md_s_idle, 0, "after a moment without input", DK_STORY_SCREEN},
    {"mappings-list-filter", md_s_filter, 0, "LEFT: the filter; a long name scrolls",
     DK_STORY_SCREEN},
    {"mappings-list-only", md_s_only, 0, "narrowed to one group", DK_STORY_SCREEN},
    {"mappings-list-empty", md_s_empty, 0, "no mappings", DK_STORY_SCREEN},
    {"mappings-one", md_s_one, 0, "one mapping (YES): encoders A to D; RIGHT opens the menu",
     DK_STORY_SCREEN},
    {"mappings-one-action", md_s_one_action, 0, "the target is an action: no dial",
     DK_STORY_SCREEN},
    {"mappings-one-turn", md_s_turn, 0, "encoder A turns FROM; this project only", DK_STORY_SCREEN},
    {"mappings-one-menu", md_s_menu, 0, "RIGHT: the menu", DK_STORY_SCREEN},
    {"mappings-learn-menu", md_s_learn_menu, 0, "RIGHT in the list: what to learn",
     DK_STORY_SCREEN},
    {"mappings-learn-actions", md_s_actions, 0, "LEARN ACTION: the actions, by module",
     DK_STORY_SCREEN},
    {"mappings-learn-actions-next", md_s_actions_next, 0, "DOWN: an action with no mapping yet",
     DK_STORY_SCREEN},
    {"mappings-learn-actions-empty", md_s_no_actions, 0, "no loaded module has an action",
     DK_STORY_SCREEN},
    {"mappings-learn-1", md_s_learn_1, 0,
     "learn, step 1: the words take the header of the stock page", DK_STORY_SCREEN},
    {"mappings-learn-2-page", md_s_learn_page, 0,
     "page or track changed: the page name shows for a second", DK_STORY_SCREEN},
    {"mappings-learn-3", md_s_learn_2, 0, "step 2: the knob is taken", DK_STORY_SCREEN},
    {"mappings-learn-4-saved", md_s_learn_saved, 0, "saved", DK_STORY_SCREEN},
    {"mappings-learn-action-1", md_s_action_1, 0, "YES on an action: its name for a second",
     DK_STORY_SCREEN},
    {"mappings-learn-action-2", md_s_action_2, 0, "then the step: no knob to turn",
     DK_STORY_SCREEN},
    {"mappings-learn-action-3", md_s_action_saved, 0, "saved", DK_STORY_SCREEN},
    {"mappings-learn-end-hint", md_s_learn_end, 0,
     "fallback where the NO key cannot light: how to end learn", DK_STORY_SCREEN},
    {"mappings-learn-full", md_s_full, 0, "no room for another mapping", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_mappings(unsigned *count)
{
    *count = (unsigned)(sizeof md_stories / sizeof md_stories[0]);
    return md_stories;
}
