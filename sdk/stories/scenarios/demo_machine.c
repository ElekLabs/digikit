/* Stories and the scenario of the demo machine (tests/fixtures/modules/demo-machine). The page code and the parameter table are the fixture's own sources, included here: the host
   draws the same pages the module draws on the emulator and on the device, and its goldens are what the device test compares the screen with.
   Stories: each of the two pages (the stock 4 x 2 grid, six cells and two placeholders, then three and five) in its typical state (the defaults), with a cell selected (its value shown), and with every value at its minimum, middle and maximum.
   Scenario: one key script played through the real parameter page behaviour (script.h), one frame after each step. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"
#include "../../../tests/fixtures/modules/demo-machine/src/page.c"

/* the host has the whole glyph set: the module's table of the glyphs it links is the device's */
const dk_glyph *demo_glyph(const char *id)
{
    return id ? dk_story_glyph(id) : 0;
}

enum { LEVEL_DEFAULT, LEVEL_MIN, LEVEL_MID, LEVEL_MAX };

/* the view with every value of the page at its default, minimum, middle or maximum, and cell `cell` of the page selected (-1: none) */
static demo_view view_at(int32_t level, uint32_t page, int32_t cell)
{
    demo_view view;
    demo_view_defaults(&view);
    for (uint32_t k = 0; k < demo_page_cells(page) && level != LEVEL_DEFAULT; k++) {
        const demo_param *p = &demo_params[page * DEMO_CELLS + k];
        view.value[page * DEMO_CELLS + k] = level == LEVEL_MIN   ? p->min
                                            : level == LEVEL_MAX ? p->max
                                                                 : (p->min + p->max) / 2;
    }
    if (cell >= 0)
        view.selected = (int32_t)(page * DEMO_CELLS) + cell;
    return view;
}

static void draw_page(const dk_canvas *c, uint32_t page, int32_t level, int32_t cell)
{
    demo_view view = view_at(level, page, cell);
    demo_page_draw(c, page, &view);
}

static void page_1(const dk_canvas *c)
{
    draw_page(c, 0, LEVEL_DEFAULT, -1);
}
static void page_1_selected(const dk_canvas *c)
{
    draw_page(c, 0, LEVEL_DEFAULT, 1);
}
static void page_1_min(const dk_canvas *c)
{
    draw_page(c, 0, LEVEL_MIN, -1);
}
static void page_1_mid(const dk_canvas *c)
{
    draw_page(c, 0, LEVEL_MID, -1);
}
static void page_1_max(const dk_canvas *c)
{
    draw_page(c, 0, LEVEL_MAX, -1);
}
static void page_2(const dk_canvas *c)
{
    draw_page(c, 1, LEVEL_DEFAULT, -1);
}
static void page_2_selected(const dk_canvas *c)
{
    draw_page(c, 1, LEVEL_DEFAULT, 1);
}
static void page_2_min(const dk_canvas *c)
{
    draw_page(c, 1, LEVEL_MIN, -1);
}
static void page_2_mid(const dk_canvas *c)
{
    draw_page(c, 1, LEVEL_MID, -1);
}
static void page_2_max(const dk_canvas *c)
{
    draw_page(c, 1, LEVEL_MAX, -1);
}

/* The key script: "turn encoder A three steps, turn encoder B one step, tap the page key SRC". It is played through the real behaviours of the parameter page (a CellPage with SRC as its page key,
   dkcontrols, the script format of script.h) at the story's block clock; the steps are the panel's own events, which the device test sends (tests/zero/demo-machine.device.test.ts). The page
   reports what it changed and the taps of its key, and the module (the page code of the fixture, src/module.c) keeps them as its selected cell and its page. */
enum { SCENARIO_STEPS = 6, SCENARIO_CELLS = 6 };
static const dk_story_step script_steps[SCENARIO_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 18, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 6, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_SRC, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_SRC, DK_STORY_RELEASE, 0, 0}, 0}};

/* the page one: the cells of the first page as the table declares them, on the stepped feel (a resting knob swallows its first event, then 6 counts are a step) */
static void scenario_script(dk_story_script *script, dk_cell cells[SCENARIO_CELLS])
{
    demo_view defaults;
    demo_view_defaults(&defaults);
    for (uint32_t i = 0; i < SCENARIO_CELLS; i++) {
        dk_cell cell = {0, demo_params[i].min, demo_params[i].max, defaults.value[i],
                        DK_FEEL_STEPPED};
        cells[i] = cell;
    }
    script->component = DK_SCRIPT_CELLS;
    script->own_page_key = 1; /* SRC, the second page key */
    script->cells = cells;
    script->cell_count = SCENARIO_CELLS;
    script->steps = script_steps;
    script->step_count = SCENARIO_STEPS;
}

static void frame(const dk_canvas *c, uint32_t n)
{
    dk_story_script script = {0};
    dk_cell cells[SCENARIO_CELLS];
    dk_story_state state;
    demo_view view;
    scenario_script(&script, cells);
    dk_story_script_play(&script, n, 0, 0, &state);
    demo_view_defaults(&view);
    for (uint32_t i = 0; i < SCENARIO_CELLS; i++)
        view.value[i] = state.value[i];
    view.selected = state.changed;
    demo_page_draw(c, state.page_taps % DEMO_PAGES, &view);
}

static void scenario_1(const dk_canvas *c)
{
    frame(c, 0);
}
static void scenario_2(const dk_canvas *c)
{
    frame(c, 2);
}
static void scenario_3(const dk_canvas *c)
{
    frame(c, 4);
}
static void scenario_4(const dk_canvas *c)
{
    frame(c, 6);
}

static const dk_story demo_machine_stories[] = {
    {"demo-machine-page-1", page_1, 0,
     "page 1, VOICE: cutoff, decay, pan, fader, tune ring and the sample slot in the 4 x 2 grid, two placeholders",
     DK_STORY_PAGE},
    {"demo-machine-page-1-selected", page_1_selected, 0,
     "page 1 with the decay cell selected: inverted, its value in place of the label",
     DK_STORY_PAGE},
    {"demo-machine-page-1-min", page_1_min, 0, "page 1 with every value at its minimum",
     DK_STORY_PAGE},
    {"demo-machine-page-1-mid", page_1_mid, 0, "page 1 with every value in the middle of its range",
     DK_STORY_PAGE},
    {"demo-machine-page-1-max", page_1_max, 0, "page 1 with every value at its maximum",
     DK_STORY_PAGE},
    {"demo-machine-page-2", page_2, 0,
     "page 2, LOCAL: the switch, the shape choice icon and the zoom, at their defaults",
     DK_STORY_PAGE},
    {"demo-machine-page-2-selected", page_2_selected, 0,
     "page 2 with the shape cell selected: its option name in place of the label", DK_STORY_PAGE},
    {"demo-machine-page-2-min", page_2_min, 0, "page 2 with every value at its minimum",
     DK_STORY_PAGE},
    {"demo-machine-page-2-mid", page_2_mid, 0, "page 2 with every value in the middle of its range",
     DK_STORY_PAGE},
    {"demo-machine-page-2-max", page_2_max, 0, "page 2 with every value at its maximum",
     DK_STORY_PAGE},
    {"demo-machine-scenario-1-start", scenario_1, 0,
     "scenario, step 1: page 1 as the machine starts, no key yet", DK_STORY_PAGE},
    {"demo-machine-scenario-2-enc-a", scenario_2, 0,
     "scenario, step 2, key ENC A, 3 steps: the cutoff turned three steps, its cell selected",
     DK_STORY_PAGE},
    {"demo-machine-scenario-3-enc-b", scenario_3, 0,
     "scenario, step 3, key ENC B, 1 step: the next cell selected by its turn, the decay one step up",
     DK_STORY_PAGE},
    {"demo-machine-scenario-4-src", scenario_4, 0,
     "scenario, step 4, key SRC (press and release): page 2 (LOCAL), where the selected cell is not shown",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_scenarios_demo_machine(unsigned *count)
{
    *count = (unsigned)(sizeof demo_machine_stories / sizeof demo_machine_stories[0]);
    return demo_machine_stories;
}
