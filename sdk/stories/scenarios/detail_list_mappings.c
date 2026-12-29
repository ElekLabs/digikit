/* Scenario: the screens of MIDI mappings that the module does not draw yet, with the shared components (detail list, side panel, plain title bar, step squares, empty
   page): sources, clash, default, project, signal, actions. One function per state. The built screens are midi_mappings.c. */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "stock_page.h"
#include "../../../modules/tool/digikit/midi-mappings/src/c/learn_icons.h"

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

static void map_mappings_sources(const dk_canvas *c)
{
    map_show(c, 13, "MANTRA PLAYER");
}
static void map_mappings_clash(const dk_canvas *c)
{
    map_show(c, 3, "TRACK 1");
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

/* learn: the words take the header rows of the stock page; `step` 1 to 3, or 0 for no squares */
static void map_learn(const dk_canvas *c, int32_t touched, const dk_glyph *icon, const char *words,
                      uint32_t step)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    const uint32_t steps = step ? 3 : 0;
    dk_sub_canvas squares;
    stock_page_draw(c, &stock_filter_page, touched);
    squares = dk_title_bar_plain_draw(c, icon, words, dk_page_dots_steps_width(steps), &style);
    dk_page_dots_steps_draw(&squares.canvas, step ? step - 1 : 0, steps, 0);
}

static void map_learn_page(const dk_canvas *c)
{
    stock_page_draw(c, &stock_amp_page, -1);
}
static void map_learn_action_1(const dk_canvas *c)
{
    map_learn(c, -1, 0, "NEXT MANTRA", 2);
}
static void map_learn_action_2(const dk_canvas *c)
{
    map_learn(c, -1, &learn_icon_move, "MOVE A CONTROL", 2);
}
static void map_learn_action_3(const dk_canvas *c)
{
    map_learn(c, -1, &learn_icon_tick, "CC 80 SAVED", 3);
}

static const dk_story mappings_stories[] = {
    {"mappings-list-signal", map_mappings_signal, 0,
     "a message just came in for the chosen mapping: the small square", DK_STORY_SCREEN},
    {"mappings-list-sources", map_mappings_sources, 0,
     "a note source; an action is listed under its module", DK_STORY_SCREEN},
    {"mappings-list-clash", map_mappings_clash, 0, "the control did something else before",
     DK_STORY_SCREEN},
    {"mappings-list-default", map_mappings_default, 0,
     "a module's default that the user did not change", DK_STORY_SCREEN},
    {"mappings-list-project", map_mappings_project, 0, "a mapping of the project", DK_STORY_SCREEN},
    {"mappings-learn-menu", map_mappings_learn_menu, 0, "RIGHT in the list: what to learn",
     DK_STORY_SCREEN},
    {"mappings-learn-actions", map_mappings_actions, 0, "LEARN ACTION: the actions, by module",
     DK_STORY_SCREEN},
    {"mappings-learn-actions-next", map_mappings_actions_next, 0,
     "DOWN: an action with no mapping yet", DK_STORY_SCREEN},
    {"mappings-learn-actions-empty", map_mappings_no_actions, 0, "no loaded module has an action",
     DK_STORY_SCREEN},
    {"mappings-learn-2-page", map_learn_page, 0,
     "page or track changed: the page name shows for a second", DK_STORY_SCREEN},
    {"mappings-learn-action-1", map_learn_action_1, 0, "YES on an action: its name for a second",
     DK_STORY_SCREEN},
    {"mappings-learn-action-2", map_learn_action_2, 0, "then the step: no knob to turn",
     DK_STORY_SCREEN},
    {"mappings-learn-action-3", map_learn_action_3, 0, "saved", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_detail_list_mappings(unsigned *count)
{
    *count = (unsigned)(sizeof mappings_stories / sizeof mappings_stories[0]);
    return mappings_stories;
}
