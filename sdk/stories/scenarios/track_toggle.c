/* Scenario: the track toggle screen under key script (script.h). The behaviour is the real TrackToggle of dkcontrols over two pages (the stock COMPRESSOR ROUTING screen: tracks 1 to 16, then L, R and FX); the frames
   draw the track grid component (<dk/ui/components/track_grid.h>) from what the behaviour reports: the page and the cells it switched. Script: TRIG 3 switches track 3 and its repeat and release are consumed, DOWN goes
   to the second page, TRIG 1 switches L there, DOWN on the last page is taken and the page stays, UP returns to the first page with track 3 still switched. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"

enum {
    TOGGLE_STEPS = 9,
    TOGGLE_PAGES = 2,
    TOGGLE_PAGE_CELLS = DK_TRACK_GRID_COLS * DK_TRACK_GRID_ROWS,
    TOGGLE_SEND_CELLS = 3,
    /* at the start: tracks 1 to 8 on, and L and R of the second page (the cells 16 and 17 over both pages) */
    TOGGLE_ON_AT_START = 0x00ff | (3 << TOGGLE_PAGE_CELLS)
};

static const dk_story_step toggle_steps[TOGGLE_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_TRIG3, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT,
     {DK_INPUT_KEY, DK_KEY_TRIG3, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_REPEAT, 0, 0},
     0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_TRIG3, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_TRIG1, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_TRIG1, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_UP, DK_STORY_PRESS, 0, 0}, 0}};

static const dk_story_script toggle_script = {
    .component = DK_SCRIPT_TOGGLE,
    .pages = TOGGLE_PAGES,
    .on_mask = TOGGLE_ON_AT_START,
    .steps = toggle_steps,
    .step_count = TOGGLE_STEPS,
};

/* the screen as the module shows it from what the behaviour reports: the page, the state of its cells, the dots from the page the toggle is on */
static void toggle_frame(const dk_canvas *c, uint32_t n)
{
    static const dk_track_span send_spans[2] = {{0, 1, "IN", 1}, {2, 2, "SEND", 0}};
    static const char *const send_label[TOGGLE_SEND_CELLS] = {"L", "R", "FX"};
    dk_story_state state;
    dk_track_cell cells[TOGGLE_PAGE_CELLS];
    dk_paging paging = {0, TOGGLE_PAGES};
    dk_track_grid screen = {
        "COMPRESSOR ROUTING", "SELECT TRACKS:", cells, TOGGLE_PAGE_CELLS, 0, 0, &paging, 0};
    dk_story_script_play(&toggle_script, n, 0, 0, &state);
    paging.page = state.page;
    for (uint32_t k = 0; k < TOGGLE_PAGE_CELLS; k++) {
        cells[k].label = 0;
        cells[k].mark = 0;
        cells[k].state = state.value[k] ? DK_TRACK_CELL_ON : DK_TRACK_CELL_OFF;
    }
    if (state.page > 0) {
        screen.subtitle = 0;
        screen.n = TOGGLE_SEND_CELLS;
        screen.spans = send_spans;
        screen.span_count = (uint32_t)(sizeof send_spans / sizeof send_spans[0]);
        for (uint32_t k = 0; k < TOGGLE_SEND_CELLS; k++)
            cells[k].label = send_label[k];
    }
    dk_track_grid_draw(c, &screen, 0);
}

static void toggle_scenario_1(const dk_canvas *c)
{
    toggle_frame(c, 0);
}
static void toggle_scenario_2(const dk_canvas *c)
{
    toggle_frame(c, 1);
}
static void toggle_scenario_3(const dk_canvas *c)
{
    toggle_frame(c, 2);
}
static void toggle_scenario_4(const dk_canvas *c)
{
    toggle_frame(c, 3);
}
static void toggle_scenario_5(const dk_canvas *c)
{
    toggle_frame(c, 4);
}
static void toggle_scenario_6(const dk_canvas *c)
{
    toggle_frame(c, 6);
}
static void toggle_scenario_7(const dk_canvas *c)
{
    toggle_frame(c, 8);
}
static void toggle_scenario_8(const dk_canvas *c)
{
    toggle_frame(c, 9);
}

static const dk_story toggle_stories[] = {
    {"track-toggle-scenario-1-start", toggle_scenario_1, 0,
     "scenario, step 1: page 1 of 2 as it opens: tracks 1 to 8 on, 9 to 16 off", DK_STORY_SCREEN},
    {"track-toggle-scenario-2-trig3", toggle_scenario_2, 0,
     "scenario, step 2, key TRIG 3: the press switches track 3 off", DK_STORY_SCREEN},
    {"track-toggle-scenario-3-repeat", toggle_scenario_3, 0,
     "scenario, step 3, key TRIG 3 repeat: the repeat is consumed and track 3 stays off",
     DK_STORY_SCREEN},
    {"track-toggle-scenario-4-release", toggle_scenario_4, 0,
     "scenario, step 4, TRIG 3 released: the release is consumed and track 3 stays off",
     DK_STORY_SCREEN},
    {"track-toggle-scenario-5-down", toggle_scenario_5, 0,
     "scenario, step 5, key DOWN: the second page: L and R on, FX off, under IN and SEND",
     DK_STORY_SCREEN},
    {"track-toggle-scenario-6-trig1", toggle_scenario_6, 0,
     "scenario, step 6, key TRIG 1: the key switches the first cell of the second page, L, off",
     DK_STORY_SCREEN},
    {"track-toggle-scenario-7-down-at-end", toggle_scenario_7, 0,
     "scenario, step 7, key DOWN: DOWN on the last page is taken and the page stays",
     DK_STORY_SCREEN},
    {"track-toggle-scenario-8-up", toggle_scenario_8, 0,
     "scenario, step 8, key UP: back to the first page, track 3 still off", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_track_toggle(unsigned *count)
{
    *count = (unsigned)(sizeof toggle_stories / sizeof toggle_stories[0]);
    return toggle_stories;
}
