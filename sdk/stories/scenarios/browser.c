/* Scenario: the preset browser's list under key script (script.h). The behaviour is the device's own MODULES browser (dkrt-menu-list's Browser, driven through the entry points the C view calls: its rows
   on screen, its sensitivity, the stock list feel and its sort); the frames draw the browser list component
   (<dk/ui/components/browser_list.h>) from its state. The name of the block scrolls as the block clock moves, advanced at each step as the device advances it at each redraw.
   Script: three seconds, three more (the first name does not fit and scrolls), DOWN twice, the level encoder turned twice (the first turn of a knob at rest is swallowed), UP. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"

enum { BROWSER_ITEMS = 6, BROWSER_LONG_ITEM = 2, BROWSER_STEPS = 10 };

static const dk_browser_item browser_items[BROWSER_ITEMS] = {
    {"A:001", "SHORT", "KICK", 0, 0, 0},
    {"A:002", "ANOTHER ONE", "SNRE", 0, 0, 0},
    {"A:003", "A VERY LONG PRESET NAME INDEED", "PERC", 0, 0, 0},
    {"A:004", "SOFT TAP", "HAT", 0, 0, 0},
    {"A:005", "DEEP SUB", "BASS", 0, 0, 0},
    {"A:006", "WARM PAD", "PAD", 0, 0, 0}};

static const dk_story_step browser_steps[BROWSER_STEPS] = {
    {DK_STEP_ADVANCE, {0, 0, 0, 0, 0}, 3 * DK_BLOCKS_PER_SECOND},
    {DK_STEP_ADVANCE, {0, 0, 0, 0, 0}, 3 * DK_BLOCKS_PER_SECOND},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, DK_INPUT_ENCODER_LEVEL, 0, 20, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, DK_INPUT_ENCODER_LEVEL, 0, 20, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_UP, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_UP, DK_STORY_RELEASE, 0, 0}, 0}};

static dk_story_entry browser_entries[BROWSER_ITEMS];

/* the browser lists the modules of the items table: its id is the item's left text */
static dk_story_script browser_script(void)
{
    dk_story_script script = {0};
    for (uint32_t i = 0; i < BROWSER_ITEMS; i++) {
        browser_entries[i].id = browser_items[i].left;
        browser_entries[i].name = browser_items[i].name;
    }
    script.component = DK_SCRIPT_LIST;
    script.entries = browser_entries;
    script.entry_count = BROWSER_ITEMS;
    script.steps = browser_steps;
    script.step_count = BROWSER_STEPS;
    return script;
}

/* what the screen keeps between two redraws: the scroll state of the block's name */
typedef struct browser_screen_state {
    const dk_canvas *list;
    dk_browser_list_style style;
    dk_browser_view view;
    dk_browser_item ordered[BROWSER_ITEMS]; /* the items in the order the browser shows them */
    dk_scroll_text scroll;
} browser_screen_state;

/* the view of the state: the rows in the browser's order, its cursor */
static void browser_order(browser_screen_state *s, const dk_story_state *state)
{
    for (uint32_t row = 0; row < BROWSER_ITEMS; row++)
        s->ordered[row] = browser_items[state->value[row]];
    s->view.cursor = state->selected;
}

/* the device redraws at each event and each tick, and the name's scroll spends the clock then */
static void browser_follow(void *arg, const dk_story_state *state)
{
    browser_screen_state *s = arg;
    browser_order(s, state);
    dk_browser_list_advance(s->list, &s->view, &s->scroll, &s->style);
}

static void browser_frame(const dk_canvas *c, uint32_t n)
{
    dk_sub_canvas title = dk_layout_inset(c, 0, 0, 0, (int32_t)c->height - 7),
                  list = dk_layout_inset(c, 2, 8, 0, 0);
    const dk_side_panel_view tab = {DK_PANEL_SIDE_LEFT, 0, 0, 0, 0, 0, 0};
    browser_screen_state s = {0};
    const dk_story_script script = browser_script();
    dk_story_state state;
    s.list = &list.canvas;
    s.style = dk_browser_list_style_stock();
    s.view = dk_browser_view_make(s.ordered, BROWSER_ITEMS);
    s.scroll = dk_scroll_text_make();
    s.style.block = dk_selection_block_style_scrolling();
    s.view.scroll = &s.scroll;
    dk_story_script_play(&script, n, browser_follow, &s, &state);
    browser_order(&s, &state);
    dk_browser_list_draw(&list.canvas, &s.view, &s.style);
    dk_title_bar_draw(&title.canvas, "LOAD PRESET > TRACK 1", 0);
    dk_side_panel_draw(c, &tab, 0);
}

static void browser_scenario_1(const dk_canvas *c)
{
    browser_frame(c, 0);
}
static void browser_scenario_2(const dk_canvas *c)
{
    browser_frame(c, 1);
}
static void browser_scenario_3(const dk_canvas *c)
{
    browser_frame(c, 2);
}
static void browser_scenario_4(const dk_canvas *c)
{
    browser_frame(c, 3);
}
static void browser_scenario_5(const dk_canvas *c)
{
    browser_frame(c, 5);
}
static void browser_scenario_6(const dk_canvas *c)
{
    browser_frame(c, 7);
}
static void browser_scenario_7(const dk_canvas *c)
{
    browser_frame(c, 8);
}
static void browser_scenario_8(const dk_canvas *c)
{
    browser_frame(c, 9);
}

static const dk_story browser_stories[] = {
    {"browser-scenario-1-start", browser_scenario_1, 0,
     "scenario, step 1: the browser as it opens: the cursor on the first row in its sort order, a name that does not fit, the scroll not begun",
     DK_STORY_SCREEN},
    {"browser-scenario-2-after-3s", browser_scenario_2, 0,
     "scenario, step 2, 3 s: after 3 s the name has scrolled to its end", DK_STORY_SCREEN},
    {"browser-scenario-3-after-6s", browser_scenario_3, 0,
     "scenario, step 3, 3 s more: after 3 s more it is on its way back", DK_STORY_SCREEN},
    {"browser-scenario-4-down", browser_scenario_4, 0,
     "scenario, step 4, key DOWN: the cursor one row down, the new name from its start",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"browser-scenario-5-down-down", browser_scenario_5, 0,
     "scenario, step 5, keys DOWN, DOWN: the cursor two rows down",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"browser-scenario-6-turn", browser_scenario_6, 0,
     "scenario, step 6, level encoder +20: a knob at rest swallows its first counts, so the cursor has not moved yet",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
    {"browser-scenario-7-turn-more", browser_scenario_7, 0,
     "scenario, step 7, level encoder +20 again: the stock list feel (6 counts a row): the cursor moves down the rows and stops at the last",
     DK_STORY_SCREEN},
    {"browser-scenario-8-up", browser_scenario_8, 0,
     "scenario, step 8, key UP: the cursor one row up", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_browser(unsigned *count)
{
    *count = (unsigned)(sizeof browser_stories / sizeof browser_stories[0]);
    return browser_stories;
}
