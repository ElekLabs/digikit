/* Scenario: the INFO page (a scroll view) under key script (script.h). The behaviour is the real ScrollView of dkcontrols over the 9 rows of a module's INFO page with the rows the screen holds (info_screen_fit, the one the device asks) (the page of the digikit menu,
   runtime/core/menu-list info_page.rs); the frames draw it with the view's own function (info_screen.c, defined by menu_proposed.c). Script: UP at the top is taken and nothing moves, the first DOWN moves the
   page a row (no dead zone), the second reaches the last position (9 rows, 7 on screen), further DOWN is taken and the page stays, FUNC + UP moves a whole screen back to the top. */
#include <dk/ui/ui.h>
#include "../../../runtime/apps/digikit-menu/src/info_screen.h"
#include "../script.h"
#include "../stories.h"

enum { INFO_ROWS = 9, INFO_STEPS = 7 };

static const dk_story_step info_steps[INFO_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_UP, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_DOWN, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_UP, DK_STORY_PRESS | DK_INPUT_FLAG_FUNC, 0, 0}, 0}};

/* `scroll_fit` is set by each frame from info_screen_fit on its canvas: one source with the device. */
static dk_story_script info_script = {
    .component = DK_SCRIPT_SCROLL,
    .scroll_rows = INFO_ROWS,
    .scroll_fit = 0,
    .steps = info_steps,
    .step_count = INFO_STEPS,
};

static const char *const info_page_labels[INFO_ROWS] = {"KIND", "VERSION", "AUTHOR", "SIZE",  "DSP",
                                                        "CPU",  "NEEDS",   "FITS",   "STATUS"};
static const char *const info_page_values[INFO_ROWS] = {
    "FX", "1.2.0", "DK", "212K", "12%", "1%", "DK-OSC", "NO: DSP 400K > 254K FREE", "LOADED"};

static void info_page_frame(const dk_canvas *c, uint32_t n)
{
    dk_story_state state;
    info_screen page = {"REVERB", info_page_labels, info_page_values, INFO_ROWS, 0};
    info_script.scroll_fit = info_screen_fit(c);
    dk_story_script_play(&info_script, n, 0, 0, &state);
    page.first = state.top;
    info_screen_draw(c, &page);
}

static void info_page_scenario_1(const dk_canvas *c)
{
    info_page_frame(c, 1);
}
static void info_page_scenario_2(const dk_canvas *c)
{
    info_page_frame(c, 2);
}
static void info_page_scenario_3(const dk_canvas *c)
{
    info_page_frame(c, 3);
}
static void info_page_scenario_4(const dk_canvas *c)
{
    info_page_frame(c, 5);
}
static void info_page_scenario_5(const dk_canvas *c)
{
    info_page_frame(c, 6);
}
static void info_page_scenario_6(const dk_canvas *c)
{
    info_page_frame(c, 7);
}

static const dk_story info_page_stories[] = {
    {"info-page-scenario-1-up-at-top", info_page_scenario_1, 0,
     "scenario, step 1, key UP: the page is at its top and stays there", DK_STORY_SCREEN},
    {"info-page-scenario-2-first-down", info_page_scenario_2, 0,
     "scenario, step 2, the first DOWN: the page moves one row at once", DK_STORY_SCREEN},
    {"info-page-scenario-3-second-down", info_page_scenario_3, 0,
     "scenario, step 3, the second DOWN: the last row rests at the bottom", DK_STORY_SCREEN},
    {"info-page-scenario-4-last-position", info_page_scenario_4, 0,
     "scenario, step 4, DOWN at the end: taken and the page stays", DK_STORY_SCREEN},
    {"info-page-scenario-5-down-at-end", info_page_scenario_5, 0,
     "scenario, step 5, DOWN again at the end: the page stays", DK_STORY_SCREEN},
    {"info-page-scenario-6-func-up", info_page_scenario_6, 0,
     "scenario, step 6, FUNC + UP: a whole screen back", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_info_page(unsigned *count)
{
    *count = (unsigned)(sizeof info_page_stories / sizeof info_page_stories[0]);
    return info_page_stories;
}
