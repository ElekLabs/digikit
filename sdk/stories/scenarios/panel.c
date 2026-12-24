/* Scenario: a list with side panels under key script (script.h). The behaviour is the real MODULES browser of the device (its focus holds the list and a left and a right panel as components); the frames draw the side panel component
   (<dk/ui/components/side_panel.h>) over a list, the open panel from what the behaviour reports. Script: LEFT opens the left panel, RIGHT goes back, RIGHT opens the right panel, NO goes back. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"

enum { PANEL_STEPS = 8, PANEL_SCENARIO_ROWS = 8, PANEL_LEFT_ITEMS = 5, PANEL_RIGHT_ITEMS = 3 };

static const dk_story_step panel_steps[PANEL_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_LEFT, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_LEFT, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_NO, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_NO, DK_STORY_RELEASE, 0, 0}, 0}};

static const dk_story_entry panel_entries[] = {{"kick", "KICK"}, {"snare", "SNARE"}};

static const dk_story_script panel_script = {
    .component = DK_SCRIPT_LIST,
    .entries = panel_entries,
    .entry_count = 2,
    .steps = panel_steps,
    .step_count = PANEL_STEPS,
};

/* the list under the panels: compact rows, the covered part hidden by the panel (the list is not shifted) */
static void panel_scenario_list_under(const dk_canvas *c)
{
    static const char *names[PANEL_SCENARIO_ROWS] = {
        "KICK DRY LONG TAIL", "KICK WET LONG TAIL", "SNARE DRY LONG TAIL", "SNARE WET LONG TAIL",
        "HAT DRY LONG TAIL",  "HAT WET LONG TAIL",  "CLAP DRY LONG TAIL",  "RIDE DRY LONG TAIL"};
    const dk_selection_row_style compact = dk_selection_row_style_stock_compact();
    dk_sub_canvas list = dk_layout_inset(c, DK_PANEL_MAIN_X_WITH_LEFT, 0, 0, 0),
                  row[PANEL_SCENARIO_ROWS];
    uint32_t shown = dk_layout_list_visible(&list.canvas, compact.pitch);
    if (shown > PANEL_SCENARIO_ROWS)
        shown = PANEL_SCENARIO_ROWS;
    dk_layout_list_rows(&list.canvas, compact.pitch, shown, row);
    for (unsigned i = 0; i < shown; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 2, &compact);
}

/* both panels as the behaviour has them: the open one with its items, the other as its edge tab */
static void panel_frame(const dk_canvas *c, uint32_t n)
{
    static const char *const left_items[PANEL_LEFT_ITEMS] = {"VIEW", "SEL BANK", "SORT", "FILTER",
                                                             "SEARCH"};
    static const char *const right_items[PANEL_RIGHT_ITEMS] = {"PREVIEW", "INFO", "DELETE"};
    dk_story_state state;
    dk_side_panel_view left = {DK_PANEL_SIDE_LEFT, 0, left_items, PANEL_LEFT_ITEMS, 0, 0, 3},
                       right = {DK_PANEL_SIDE_RIGHT, 0, right_items, PANEL_RIGHT_ITEMS, 0, 0, 0};
    dk_story_script_play(&panel_script, n, 0, 0, &state);
    left.open = state.panel == (int32_t)DK_PANEL_SIDE_LEFT;
    right.open = state.panel == (int32_t)DK_PANEL_SIDE_RIGHT;
    panel_scenario_list_under(c);
    dk_side_panel_draw(c, &left, 0);
    dk_side_panel_draw(c, &right, 0);
}

static void panel_scenario_1(const dk_canvas *c)
{
    panel_frame(c, 0);
}
static void panel_scenario_2(const dk_canvas *c)
{
    panel_frame(c, 1);
}
static void panel_scenario_3(const dk_canvas *c)
{
    panel_frame(c, 3);
}
static void panel_scenario_4(const dk_canvas *c)
{
    panel_frame(c, 5);
}
static void panel_scenario_5(const dk_canvas *c)
{
    panel_frame(c, 8);
}

static const dk_story panel_stories[] = {
    {"panel-scenario-1-start", panel_scenario_1, 0,
     "scenario, step 1: both panels closed: the two edge tabs over the list", DK_STORY_PAGE},
    {"panel-scenario-2-left", panel_scenario_2, 0,
     "scenario, step 2, key LEFT: the left panel opens over the list", DK_STORY_PAGE},
    {"panel-scenario-3-back", panel_scenario_3, 0,
     "scenario, step 3, key RIGHT: RIGHT returns to the list; the left panel is closed",
     DK_STORY_PAGE},
    {"panel-scenario-4-right", panel_scenario_4, 0,
     "scenario, step 4, key RIGHT: RIGHT opens the right panel", DK_STORY_PAGE},
    {"panel-scenario-5-no", panel_scenario_5, 0,
     "scenario, step 5, key NO: NO on its tap panel_steps from the panel back to the list",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_scenarios_panel(unsigned *count)
{
    *count = (unsigned)(sizeof panel_stories / sizeof panel_stories[0]);
    return panel_stories;
}
