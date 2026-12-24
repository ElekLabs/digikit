/* Stories and the scenario of the demo effect (tests/fixtures/modules/demo-fx): a digikit FX page design, on the device once fx step F6 adds an FX canvas hook (until then the effect is on
   the stock FX page and only these host stories draw the design). The page code and the parameter table are the fixture's own sources, included here.
   Stories: the parameter page in its typical state, with a cell selected, and with every value at its minimum and maximum; the route page with each route state of the route component.
   Scenario: one key script played through the real parameter page behaviour (script.h), one frame after each step. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"
#include "../../../tests/fixtures/modules/demo-fx/src/page.c"

/* the host has the whole glyph set: the module's table of the glyphs it links is the device's */
const dk_glyph *fxdemo_glyph(const char *id)
{
    return id ? dk_story_glyph(id) : 0;
}

enum { FX_LEVEL_DEFAULT, FX_LEVEL_MIN, FX_LEVEL_MAX };
enum { FX_BOTH = DK_ROUTE_MASTER | DK_ROUTE_SEND };

/* the view with the values at their default, minimum or maximum, parameter `cell` selected (-1: none), and the routes allowed and in force */
static fxdemo_view fx_view_at(int32_t level, int32_t cell, uint32_t allowed, uint32_t active)
{
    fxdemo_view view;
    fxdemo_view_defaults(&view);
    for (uint32_t i = 0; i < FXDEMO_PARAMS && level != FX_LEVEL_DEFAULT; i++)
        view.value[i] = level == FX_LEVEL_MIN ? fxdemo_params[i].min : fxdemo_params[i].max;
    view.selected = cell;
    view.allowed = allowed;
    view.active = active;
    return view;
}

static void fx_draw_page(const dk_canvas *c, uint32_t page, int32_t level, int32_t cell,
                         uint32_t allowed, uint32_t active)
{
    fxdemo_view view = fx_view_at(level, cell, allowed, active);
    fxdemo_page_draw(c, page, &view);
}
static void fx_params(const dk_canvas *c)
{
    fx_draw_page(c, 0, FX_LEVEL_DEFAULT, -1, FX_BOTH, DK_ROUTE_MASTER);
}
static void fx_params_selected(const dk_canvas *c)
{
    fx_draw_page(c, 0, FX_LEVEL_DEFAULT, 1, FX_BOTH, DK_ROUTE_MASTER);
}
static void fx_params_min(const dk_canvas *c)
{
    fx_draw_page(c, 0, FX_LEVEL_MIN, -1, FX_BOTH, DK_ROUTE_MASTER);
}
static void fx_params_max(const dk_canvas *c)
{
    fx_draw_page(c, 0, FX_LEVEL_MAX, -1, FX_BOTH, DK_ROUTE_MASTER);
}
static void fx_route_insert(const dk_canvas *c)
{
    fx_draw_page(c, 1, FX_LEVEL_DEFAULT, -1, DK_ROUTE_MASTER, DK_ROUTE_MASTER);
}
static void fx_route_send(const dk_canvas *c)
{
    fx_draw_page(c, 1, FX_LEVEL_DEFAULT, -1, DK_ROUTE_SEND, DK_ROUTE_SEND);
}
static void fx_route_both(const dk_canvas *c)
{
    fx_draw_page(c, 1, FX_LEVEL_DEFAULT, -1, FX_BOTH, DK_ROUTE_MASTER);
}
static void fx_route_both_send(const dk_canvas *c)
{
    fx_draw_page(c, 1, FX_LEVEL_DEFAULT, -1, FX_BOTH, DK_ROUTE_SEND);
}

/* The key script: "turn the mix down, turn the time up, turn the feedback down, turn the mode one step, tap the page key FX, move the effect to a send". The turns and the page key are played through the
   real behaviour of a parameter page (a CellPage with FX as its page key, dkcontrols, the script format of script.h) at the story's block clock; a resting knob swallows its first event (the 8 counts before each turn), then 6 counts are a step. The route change is
   SETTINGS > FX ROUTING on the device, not an event of the FX page: the frame after the script applies it to the view. */
enum { FX_SCRIPT_STEPS = 10 };
static const dk_story_step fx_steps[FX_SCRIPT_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, -162, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 48, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 2, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 2, 0, -30, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 3, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 3, 0, 6, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_FX, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_FX, DK_STORY_RELEASE, 0, 0}, 0}};

/* the cells of the parameter page as the table declares them, on the stepped feel; the mode is a choice */
static void fx_script(dk_story_script *script, dk_cell cells[FXDEMO_PARAMS])
{
    fxdemo_view defaults;
    fxdemo_view_defaults(&defaults);
    for (uint32_t i = 0; i < FXDEMO_PARAMS; i++) {
        const int32_t choice = fxdemo_params[i].kind == FXDEMO_CHOICE;
        dk_cell cell = {(uint32_t)choice, fxdemo_params[i].min, fxdemo_params[i].max,
                        defaults.value[i], DK_FEEL_STEPPED};
        cells[i] = cell;
    }
    script->component = DK_SCRIPT_CELLS;
    script->own_page_key = 4; /* FX, the fifth page key */
    script->cells = cells;
    script->cell_count = FXDEMO_PARAMS;
    script->steps = fx_steps;
    script->step_count = FX_SCRIPT_STEPS;
}

/* the view after the first `n` steps; `route_send`: the route change after the script */
static void fx_frame(const dk_canvas *c, uint32_t n, int32_t route_send)
{
    dk_story_script script = {0};
    dk_cell cells[FXDEMO_PARAMS];
    dk_story_state state;
    fxdemo_view view;
    fx_script(&script, cells);
    dk_story_script_play(&script, n, 0, 0, &state);
    fxdemo_view_defaults(&view);
    for (uint32_t i = 0; i < FXDEMO_PARAMS; i++)
        view.value[i] = state.value[i];
    view.selected = state.changed;
    if (route_send) {
        view.active = DK_ROUTE_SEND;
        view.selected = -1;
    }
    fxdemo_page_draw(c, state.page_taps % FXDEMO_PAGES, &view);
}

static void fx_scenario_1(const dk_canvas *c)
{
    fx_frame(c, 0, 0);
}
static void fx_scenario_2(const dk_canvas *c)
{
    fx_frame(c, 2, 0);
}
static void fx_scenario_3(const dk_canvas *c)
{
    fx_frame(c, 4, 0);
}
static void fx_scenario_4(const dk_canvas *c)
{
    fx_frame(c, 6, 0);
}
static void fx_scenario_5(const dk_canvas *c)
{
    fx_frame(c, 8, 0);
}
static void fx_scenario_6(const dk_canvas *c)
{
    fx_frame(c, 10, 0);
}
static void fx_scenario_7(const dk_canvas *c)
{
    fx_frame(c, 10, 1);
}

static const dk_story demo_fx_stories[] = {
    {"demo-fx-params", fx_params, 0,
     "digikit FX page design: the stock 4 x 2 grid: mix, time, feedback and mode at their defaults, placeholders in the other cells",
     DK_STORY_PAGE},
    {"demo-fx-params-selected", fx_params_selected, 0,
     "digikit FX page design: the grid with the time cell selected: inverted, its value in place of the label",
     DK_STORY_PAGE},
    {"demo-fx-params-min", fx_params_min, 0,
     "digikit FX page design: the grid with every value at its minimum", DK_STORY_PAGE},
    {"demo-fx-params-max", fx_params_max, 0,
     "digikit FX page design: the grid with every value at its maximum", DK_STORY_PAGE},
    {"demo-fx-route-insert", fx_route_insert, 0,
     "digikit FX page design: the route page: an insert, the one route the effect allows is the master",
     DK_STORY_PAGE},
    {"demo-fx-route-send", fx_route_send, 0,
     "digikit FX page design: the route page: a send only effect, the one route is the send",
     DK_STORY_PAGE},
    {"demo-fx-route-both", fx_route_both, 0,
     "digikit FX page design: the route page: both routes allowed, the master in force",
     DK_STORY_PAGE},
    {"demo-fx-route-both-send", fx_route_both_send, 0,
     "digikit FX page design: the route page: both routes allowed, the send in force",
     DK_STORY_PAGE},
    {"demo-fx-scenario-1-start", fx_scenario_1, 0,
     "digikit FX page design, scenario, step 1: the grid as the effect starts, no key yet",
     DK_STORY_PAGE},
    {"demo-fx-scenario-2-enc-a-down", fx_scenario_2, 0,
     "digikit FX page design, scenario, step 2, key ENC A, 27 steps down: the mix turned down, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-3-enc-b", fx_scenario_3, 0,
     "digikit FX page design, scenario, step 3, key ENC B, 8 steps up: the time turned up, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-4-enc-c", fx_scenario_4, 0,
     "digikit FX page design, scenario, step 4, key ENC C, 5 steps down: the feedback turned down, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-5-enc-d-mode", fx_scenario_5, 0,
     "digikit FX page design, scenario, step 5, key ENC D, one step: the mode one option on, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-6-fx", fx_scenario_6, 0,
     "digikit FX page design, scenario, step 6, key FX: the route page, the master in force",
     DK_STORY_PAGE},
    {"demo-fx-scenario-7-route-send", fx_scenario_7, 0,
     "digikit FX page design, scenario, step 7, FX ROUTING: SEND: the effect moved to the send, the send tag inverted",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_scenarios_demo_fx(unsigned *count)
{
    *count = (unsigned)(sizeof demo_fx_stories / sizeof demo_fx_stories[0]);
    return demo_fx_stories;
}
