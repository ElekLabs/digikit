/* Stories and the scenario of the demo effect (tests/fixtures/modules/demo-fx): a digikit FX page design, on the device once fx step F6 adds an FX canvas hook (until then the effect is on
   the stock FX page and only these host stories draw the design). The page code and the parameter table are the fixture's own sources, included here.
   Stories: the parameter page in its typical state, with a cell selected, and with every value at its minimum and maximum; the route page with each route state of the route component.
   Scenario: one key script (`script` below) played step by step on the state of the design, one frame after each step; a step only changes the view the way a module's FX page would. */
#include <dk/ui/ui.h>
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

/* The key script: "turn the mix down, turn the time up, turn the feedback down, turn the mode one step, page to the routes, move the effect to a send". A step is a turn of the encoder of a cell of
   the page shown (it selects the cell and moves its value by `delta`), the page key, or a route change (SETTINGS > FX ROUTING on the device, not a key of the FX page). */
typedef enum fx_step_kind { FX_STEP_START, FX_STEP_TURN, FX_STEP_PAGE, FX_STEP_ROUTE } fx_step_kind;
typedef struct fx_step {
    const char *key; /* the key, turn or menu pick of the step; NULL for the start */
    fx_step_kind kind;
    int32_t cell;  /* the cell of a turn */
    int32_t delta; /* the turn, in counts */
} fx_step;
static const fx_step fx_script[] = {
    {0, FX_STEP_START, 0, 0},
    {"ENC A -27", FX_STEP_TURN, 0, -27},
    {"ENC B +8", FX_STEP_TURN, 1, 8},
    {"ENC C -5", FX_STEP_TURN, 2, -5},
    {"ENC D +1", FX_STEP_TURN, 3, 1},
    {"FX", FX_STEP_PAGE, 0, 0},
    {"FX ROUTING: SEND", FX_STEP_ROUTE, 0, 0},
};
enum { FX_STEPS = sizeof fx_script / sizeof fx_script[0] };

/* the state of the design after the first `n` steps of the script: the view and the page shown */
static void fx_play(uint32_t n, fxdemo_view *view, uint32_t *page)
{
    fxdemo_view_defaults(view);
    *page = 0;
    for (uint32_t s = 1; s <= n && s < FX_STEPS; s++) {
        if (fx_script[s].kind == FX_STEP_PAGE) {
            *page = (*page + 1) % FXDEMO_PAGES;
        } else if (fx_script[s].kind == FX_STEP_ROUTE) {
            view->active = DK_ROUTE_SEND;
            view->selected = -1;
        } else {
            uint32_t i = (uint32_t)fx_script[s].cell;
            int32_t v = view->value[i] + fx_script[s].delta;
            view->value[i] = v < fxdemo_params[i].min   ? fxdemo_params[i].min
                             : v > fxdemo_params[i].max ? fxdemo_params[i].max
                                                        : v;
            view->selected = (int32_t)i;
        }
    }
}

static void fx_frame(const dk_canvas *c, uint32_t n)
{
    fxdemo_view view;
    uint32_t page;
    fx_play(n, &view, &page);
    fxdemo_page_draw(c, page, &view);
}
static void fx_scenario_1(const dk_canvas *c)
{
    fx_frame(c, 0);
}
static void fx_scenario_2(const dk_canvas *c)
{
    fx_frame(c, 1);
}
static void fx_scenario_3(const dk_canvas *c)
{
    fx_frame(c, 2);
}
static void fx_scenario_4(const dk_canvas *c)
{
    fx_frame(c, 3);
}
static void fx_scenario_5(const dk_canvas *c)
{
    fx_frame(c, 4);
}
static void fx_scenario_6(const dk_canvas *c)
{
    fx_frame(c, 5);
}
static void fx_scenario_7(const dk_canvas *c)
{
    fx_frame(c, 6);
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
     "digikit FX page design, scenario, step 2, key ENC A -27: the mix turned down, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-3-enc-b", fx_scenario_3, 0,
     "digikit FX page design, scenario, step 3, key ENC B +8: the time turned up, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-4-enc-c", fx_scenario_4, 0,
     "digikit FX page design, scenario, step 4, key ENC C -5: the feedback turned down, its cell selected",
     DK_STORY_PAGE},
    {"demo-fx-scenario-5-enc-d-mode", fx_scenario_5, 0,
     "digikit FX page design, scenario, step 5, key ENC D +1: the mode one option on, its cell selected",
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
