/* Scenario: the screens of MIDI mappings, drawn with the shared components (detail list, side panel, plain title bar, step squares, empty page). One function per state.
   The dial of one mapping and the picture of the empty list belong to the MIDI module and are not here. */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "screen_icons.h"

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

/* mappings of CC, NRPN and notes: {name, value, keys, left, right, state, alert, header} */
static const dk_detail_list_item map_mapped[] = {
    {"CUTOFF", "CC 74", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
    {"DECAY", "CC 75", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
    {"GRAIN SPRAY AMT", "NRPN 127:127", {0, 0, 0}, 0, "CHAN 16", 0, 0, 0},
    {"SHOT START", "CC 20", {0, 0, 0}, 0, "CHAN 2", "REPLACES FILTER FREQ", 0, 0},
    {"TRACK 2", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"PLUCK DECAY", "CC 21", {0, 0, 0}, 0, "CHAN 1", "MODULE NOT LOADED", 0, 0},
    {"FILTER PAN", "CC 10", {0, 0, 0}, 0, "CHAN 1", "MODULE DEFAULT", 0, 0},
    {"FILTER ENV", "NRPN 1:20", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
    {"FX", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"DELAY TIME", "CC 82", {0, 0, 0}, 0, "CHAN 1", "THIS PROJECT", 0, 0},
    {"FEEDBACK", "CC 83", {0, 0, 0}, 0, "CHAN 1", "THIS PROJECT", 0, 0},
    {"REVERB MIX", "CC 91", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
    {"MANTRA PLAYER", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"RANDOM MANTRA", "NOTE C3", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
};

/* the actions a user can learn, grouped by module; SHOT has none, so it is not listed */
static const dk_detail_list_item map_actions[] = {
    {"NEXT MANTRA", 0, {0, 0, 0}, 0, 0, 0, 0, 0},
    {"PREV MANTRA", 0, {0, 0, 0}, 0, 0, 0, 0, 0},
    {"RANDOM MANTRA", "NOTE C3", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
    {"TRACK MANAGER", 0, {0, 0, 0}, 0, 0, 0, 0, 1},
    {"NEXT TRACK", "CC 102", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
    {"PREV TRACK", "CC 103", {0, 0, 0}, 0, "CHAN 1", 0, 0, 0},
};

/* The owner of the rows says how many items it has and where the opened one is: headings are no items. */
static void map_count_items(dk_detail_list_view *v)
{
    for (uint32_t i = 0; i < v->count; i++) {
        if (v->items[i].header)
            continue;
        v->item_position += i < v->cursor;
        v->item_count++;
    }
}

static dk_detail_list_view map_list_view(const dk_detail_list_item *items, uint32_t count,
                                         uint32_t cursor, const char *group)
{
    dk_detail_list_view v = {0};
    v.items = items;
    v.count = count;
    v.cursor = cursor;
    v.group = group;
    v.device = dk_story_device();
    map_count_items(&v);
    return v;
}

static void map_show(const dk_canvas *c, uint32_t cursor, const char *group)
{
    const dk_detail_list_view v = map_list_view(map_mapped, COUNT(map_mapped), cursor, group);
    dk_detail_list_draw(c, &v);
}

static void map_mappings_list(const dk_canvas *c)
{
    map_show(c, 0, "TRACK 1");
}
static void map_mappings_sources(const dk_canvas *c)
{
    map_show(c, 13, "MANTRA PLAYER");
}
static void map_mappings_long(const dk_canvas *c)
{
    map_show(c, 2, "TRACK 1");
}
static void map_mappings_clash(const dk_canvas *c)
{
    map_show(c, 3, "TRACK 1");
}
static void map_mappings_missing(const dk_canvas *c)
{
    map_show(c, 5, "TRACK 2");
}
static void map_mappings_default(const dk_canvas *c)
{
    map_show(c, 6, "TRACK 2");
}
static void map_mappings_project(const dk_canvas *c)
{
    map_show(c, 9, "FX");
}
static void map_mappings_signal(const dk_canvas *c)
{
    dk_detail_list_view v = map_list_view(map_mapped, COUNT(map_mapped), 0, "TRACK 1");
    v.signal = 1;
    dk_detail_list_draw(c, &v);
}
static void map_mappings_idle(const dk_canvas *c)
{
    dk_detail_list_view v = map_list_view(map_mapped, COUNT(map_mapped), 0, "TRACK 1");
    v.hint = "LEARN";
    dk_detail_list_draw(c, &v);
}
/* narrowed to one group: the rows of the group only */
static void map_mappings_only(const dk_canvas *c)
{
    dk_detail_list_view v = map_list_view(map_mapped, 4, 0, "TRACK 1");
    v.narrowed = 1;
    dk_detail_list_draw(c, &v);
}

/* LEFT: the filter, at one moment of the long name's scroll: the side panel with ALL and the groups, and beside it the names of the group under its cursor */
static void map_mappings_filter(const dk_canvas *c)
{
    static const char *const groups[] = {"ALL", "TRACK 1", "TRACK 2", "FX", "MANTRA PLAYER"};
    const char *shown[COUNT(groups)];
    dk_side_panel_style style = dk_side_panel_style_stock();
    dk_side_panel_view left = {DK_PANEL_SIDE_LEFT, 1, shown, COUNT(groups), 0, 0, 1};
    dk_detail_list_view v = map_list_view(map_mapped, 4, 2, "TRACK 1");
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_sub_canvas names = dk_canvas_sub(c, 74, 0, (int32_t)c->width - 74, (int32_t)c->height);
    dk_scroll_text_follow(&scroll, map_mapped[2].name);
    scroll.offset = 4;
    for (uint32_t i = 0; i < COUNT(groups); i++)
        shown[i] = groups[i] + (i == 1 ? dk_scroll_text_offset(&scroll, groups[i]) : 0);
    style.left_w = 69;
    v.scroll = &scroll;
    dk_side_panel_draw(c, &left, &style);
    dk_detail_list_names_draw(&names.canvas, &v);
}

/* RIGHT in the list: what to learn */
static void map_mappings_learn_menu(const dk_canvas *c)
{
    static const char *const items[] = {"LEARN KNOB", "LEARN ACTION"};
    const dk_side_panel_view right = {DK_PANEL_SIDE_RIGHT, 1, items, 2, 0, 0, 0};
    map_show(c, 0, "TRACK 1");
    dk_side_panel_draw(c, &right, 0);
}

static void map_actions_at(const dk_canvas *c, uint32_t cursor)
{
    const dk_detail_list_view v =
        map_list_view(map_actions, COUNT(map_actions), cursor, "MANTRA PLAYER");
    dk_detail_list_draw(c, &v);
}
static void map_mappings_actions(const dk_canvas *c)
{
    map_actions_at(c, 0);
}
static void map_mappings_actions_next(const dk_canvas *c)
{
    map_actions_at(c, 2);
}
static void map_mappings_no_actions(const dk_canvas *c)
{
    dk_empty_page_draw(c, 0, "NO ACTIONS", 0);
}
/* the picture of this page belongs to the MIDI module: the story gives a plain frame in its place */
static void map_mappings_empty(const dk_canvas *c)
{
    static const uint32_t frame[4] = {0xfff00000u, 0x80100000u, 0x80100000u, 0xfff00000u};
    static const dk_glyph picture = {4, 12, DK_GLYPH_KIND_STATIC, 0, 1, 0, 0, 0, frame, 0, 0};
    dk_empty_page_draw(c, &picture, "NO MAPPINGS", "LEARN");
}

/* the stock parameter page as a picture of ours, at the stock places: header rows 0..9, the left column, the knobs from row 12 */
typedef struct map_stock_page {
    const char *title;
    const char *label[8];
    int32_t knob[8];
} map_stock_page;
static const map_stock_page map_filter_page = {
    "FILTER (1/2)",
    {"ATK", "DEC", "SUS", "REL", "FREQ", "RESO", "TYPE", "ENV"},
    {10, 70, 100, 40, 86, 30, 0, 90}};
static const map_stock_page map_amp_page = {
    "AMPLITUDE",
    {"ATK", "HOLD", "DEC", "OVR", "DEL", "REV", "PAN", "VOL"},
    {0, 127, 50, 0, 20, 40, 64, 100}};

static void map_rounded_invert(const dk_canvas *c, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    c->invert_rect(c, x0, y0, x1, y1);
    c->invert_rect(c, x0, y0, x0, y0);
    c->invert_rect(c, x1, y0, x1, y0);
    c->invert_rect(c, x0, y1, x0, y1);
    c->invert_rect(c, x1, y1, x1, y1);
}

static void map_centred(const dk_canvas *c, int32_t x, int32_t y, const char *s)
{
    c->text(c, x - c->text_width(c, s) / 2, y, s);
}

static void map_stock_page_draw(const dk_canvas *c, const map_stock_page *page, int32_t touched)
{
    c->text(c, 2, 2, "A01");
    map_rounded_invert(c, 0, 0, 15, 8);
    c->text(c, 21, 2, page->title);
    map_rounded_invert(c, 18, 0, 127, 8);
    c->frame_rect(c, 0, 13, 18, 35, 1);
    map_centred(c, 9, 16, "TRK");
    map_centred(c, 9, 26, "1");
    c->frame_rect(c, 4, 40, 10, 55, 1);
    c->fill_rect(c, 6, 45, 8, 53, 1);
    map_centred(c, 8, 58, "LEV");
    for (int32_t i = 0; i < 8; i++) {
        dk_sub_canvas box =
            dk_canvas_sub(c, 21 + (i % 4) * DK_PARAM_CELL_PITCH,
                          12 + (i / 4) * (DK_PARAM_ROW_PITCH - 1), DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell = dk_param_cell_make(page->label[i], 0, page->knob[i], 0, 127);
        cell.selected = (uint32_t)(i == touched);
        cell.value_text = "86";
        dk_param_cell_draw(&box.canvas, &cell, dk_story_glyph("widget/knob"), 0);
    }
}

/* learn: the words take the header rows of the stock page; `step` 1 to 3, or 0 for no squares */
static void map_learn(const dk_canvas *c, int32_t touched, const dk_glyph *icon, const char *words,
                      uint32_t step)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    const uint32_t steps = step ? 3 : 0;
    dk_sub_canvas squares;
    map_stock_page_draw(c, &map_filter_page, touched);
    squares = dk_title_bar_plain_draw(c, icon, words, dk_page_dots_steps_width(steps), &style);
    dk_page_dots_steps_draw(&squares.canvas, step ? step - 1 : 0, steps, 0);
}

static void map_learn_1(const dk_canvas *c)
{
    map_learn(c, -1, &screen_icon_turn, "TURN A KNOB", 1);
}
static void map_learn_page(const dk_canvas *c)
{
    map_stock_page_draw(c, &map_amp_page, -1);
}
static void map_learn_3(const dk_canvas *c)
{
    map_learn(c, 4, &screen_icon_move, "MOVE A CONTROL", 2);
}
static void map_learn_saved(const dk_canvas *c)
{
    map_learn(c, 4, &screen_icon_tick, "CC 74 SAVED", 3);
}
static void map_learn_action_1(const dk_canvas *c)
{
    map_learn(c, -1, 0, "NEXT MANTRA", 2);
}
static void map_learn_action_2(const dk_canvas *c)
{
    map_learn(c, -1, &screen_icon_move, "MOVE A CONTROL", 2);
}
static void map_learn_action_3(const dk_canvas *c)
{
    map_learn(c, -1, &screen_icon_tick, "CC 80 SAVED", 3);
}
static void map_learn_full(const dk_canvas *c)
{
    map_learn(c, -1, &screen_icon_warn, "LIST FULL", 0);
}
static void map_learn_end(const dk_canvas *c)
{
    map_learn(c, -1, 0, "NO: CANCEL", 1);
}

static const dk_story mappings_stories[] = {
    {"mappings-list", map_mappings_list, 0,
     "the list: the group, the chosen mapping opened, what comes next", DK_STORY_SCREEN},
    {"mappings-list-signal", map_mappings_signal, 0,
     "a message just came in for the chosen mapping: the small square", DK_STORY_SCREEN},
    {"mappings-list-sources", map_mappings_sources, 0,
     "a note source; an action is listed under its module", DK_STORY_SCREEN},
    {"mappings-list-long", map_mappings_long, 0,
     "a name of 15 letters with NRPN 127:127 on channel 16", DK_STORY_SCREEN},
    {"mappings-list-clash", map_mappings_clash, 0, "the control did something else before",
     DK_STORY_SCREEN},
    {"mappings-list-missing", map_mappings_missing, 0, "the module is not loaded", DK_STORY_SCREEN},
    {"mappings-list-default", map_mappings_default, 0,
     "a module's default that the user did not change", DK_STORY_SCREEN},
    {"mappings-list-project", map_mappings_project, 0, "a mapping of the project", DK_STORY_SCREEN},
    {"mappings-list-idle", map_mappings_idle, 0, "after a moment without input", DK_STORY_SCREEN},
    {"mappings-list-filter", map_mappings_filter, 0, "LEFT: the filter; a long name scrolls",
     DK_STORY_SCREEN},
    {"mappings-list-only", map_mappings_only, 0, "narrowed to one group", DK_STORY_SCREEN},
    {"mappings-list-empty", map_mappings_empty, 0,
     "no mappings; the module's picture stands where the frame is", DK_STORY_SCREEN},
    {"mappings-learn-menu", map_mappings_learn_menu, 0, "RIGHT in the list: what to learn",
     DK_STORY_SCREEN},
    {"mappings-learn-actions", map_mappings_actions, 0, "LEARN ACTION: the actions, by module",
     DK_STORY_SCREEN},
    {"mappings-learn-actions-next", map_mappings_actions_next, 0,
     "DOWN: an action with no mapping yet", DK_STORY_SCREEN},
    {"mappings-learn-actions-empty", map_mappings_no_actions, 0, "no loaded module has an action",
     DK_STORY_SCREEN},
    {"mappings-learn-1", map_learn_1, 0,
     "learn, step 1: the words take the header of the stock page", DK_STORY_SCREEN},
    {"mappings-learn-2-page", map_learn_page, 0,
     "page or track changed: the page name shows for a second", DK_STORY_SCREEN},
    {"mappings-learn-3", map_learn_3, 0, "step 2: the knob is taken", DK_STORY_SCREEN},
    {"mappings-learn-4-saved", map_learn_saved, 0, "saved", DK_STORY_SCREEN},
    {"mappings-learn-action-1", map_learn_action_1, 0, "YES on an action: its name for a second",
     DK_STORY_SCREEN},
    {"mappings-learn-action-2", map_learn_action_2, 0, "then the step: no knob to turn",
     DK_STORY_SCREEN},
    {"mappings-learn-action-3", map_learn_action_3, 0, "saved", DK_STORY_SCREEN},
    {"mappings-learn-end-hint", map_learn_end, 0,
     "fallback where the NO key cannot light: how to end learn", DK_STORY_SCREEN},
    {"mappings-learn-full", map_learn_full, 0, "no room for another mapping", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_detail_list_mappings(unsigned *count)
{
    *count = (unsigned)(sizeof mappings_stories / sizeof mappings_stories[0]);
    return mappings_stories;
}
