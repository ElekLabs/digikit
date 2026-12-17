/* Stories and the scenario of the demo machine (tests/fixtures/modules/demo-machine). The page code and the parameter table are the fixture's own sources, included here: the host
   draws the same pages the module draws on the emulator and on the device, and its goldens are what the device test compares the screen with.
   Stories: each of the three pages (the stock 4 x 2 grid, three cells and five placeholders) in its typical state (the defaults), with a cell selected (its value shown), and with every value at its minimum, middle and maximum.
   Scenario: one key script (`script` below) played step by step on the state a module keeps, one frame after each step. The behaviours themselves (the turn that edits a
   word, the page key) are the firmware's on the device; here a step only changes the view the way the module's pages do (src/module.c). */
#include <dk/ui.h>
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
    for (uint32_t k = 0; k < DEMO_CELLS && level != LEVEL_DEFAULT; k++) {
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
static void page_3(const dk_canvas *c)
{
    draw_page(c, 2, LEVEL_DEFAULT, -1);
}
static void page_3_selected(const dk_canvas *c)
{
    draw_page(c, 2, LEVEL_DEFAULT, 1);
}
static void page_3_min(const dk_canvas *c)
{
    draw_page(c, 2, LEVEL_MIN, -1);
}
static void page_3_mid(const dk_canvas *c)
{
    draw_page(c, 2, LEVEL_MID, -1);
}
static void page_3_max(const dk_canvas *c)
{
    draw_page(c, 2, LEVEL_MAX, -1);
}

/* The key script: "turn encoder A three steps, select the next cell, page to page 2". A step is a turn of the encoder of a cell of the page shown (it selects the cell and moves its
   value by `delta`) or the page key. Its key names are the panel's logical keys, which the device test sends (tests/zero/demo-machine.device.test.ts). */
typedef struct step {
    const char *key; /* the panel key or turn of the step; NULL for the start */
    int32_t cell;    /* the cell of the turn */
    int32_t delta;   /* the turn, in counts; 0 for the page key */
    int32_t page_key;
} step;
static const step script[] = {
    {0, 0, 0, 0},
    {"ENC A +3", 0, 3, 0},
    {"ENC B +1", 1, 1, 0},
    {"SRC", 0, 0, 1},
};
enum { STEPS = sizeof script / sizeof script[0] };

/* the state a module keeps after the first `n` steps of the script: the view and the page shown */
static void play(uint32_t n, demo_view *view, uint32_t *page)
{
    demo_view_defaults(view);
    *page = 0;
    for (uint32_t s = 1; s <= n && s < STEPS; s++) {
        if (script[s].page_key) {
            *page = (*page + 1) % DEMO_PAGES;
        } else {
            uint32_t i = *page * DEMO_CELLS + (uint32_t)script[s].cell;
            int32_t v = view->value[i] + script[s].delta;
            view->value[i] = v < demo_params[i].min   ? demo_params[i].min
                             : v > demo_params[i].max ? demo_params[i].max
                                                      : v;
            view->selected = (int32_t)i;
        }
    }
}

static void frame(const dk_canvas *c, uint32_t n)
{
    demo_view view;
    uint32_t page;
    play(n, &view, &page);
    demo_page_draw(c, page, &view);
}

static void scenario_1(const dk_canvas *c)
{
    frame(c, 0);
}
static void scenario_2(const dk_canvas *c)
{
    frame(c, 1);
}
static void scenario_3(const dk_canvas *c)
{
    frame(c, 2);
}
static void scenario_4(const dk_canvas *c)
{
    frame(c, 3);
}

static const dk_story demo_machine_stories[] = {
    {"demo-machine-page-1", page_1, 0,
     "page 1, FILTER: a value-glyph cutoff, a value-glyph decay and a bipolar pan in the 4 x 2 grid, five placeholders",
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
     "page 2, OUTPUT: a fader, a switch and the tune ring, at their defaults", DK_STORY_PAGE},
    {"demo-machine-page-2-selected", page_2_selected, 0,
     "page 2 with the switch cell selected: its state shown as text", DK_STORY_PAGE},
    {"demo-machine-page-2-min", page_2_min, 0, "page 2 with every value at its minimum",
     DK_STORY_PAGE},
    {"demo-machine-page-2-mid", page_2_mid, 0, "page 2 with every value in the middle of its range",
     DK_STORY_PAGE},
    {"demo-machine-page-2-max", page_2_max, 0, "page 2 with every value at its maximum",
     DK_STORY_PAGE},
    {"demo-machine-page-3", page_3, 0,
     "page 3, SAMPLE: the sample slot, the shape choice icon and the zoom, at their defaults",
     DK_STORY_PAGE},
    {"demo-machine-page-3-selected", page_3_selected, 0,
     "page 3 with the shape cell selected: its option name in place of the label", DK_STORY_PAGE},
    {"demo-machine-page-3-min", page_3_min, 0, "page 3 with every value at its minimum",
     DK_STORY_PAGE},
    {"demo-machine-page-3-mid", page_3_mid, 0, "page 3 with every value in the middle of its range",
     DK_STORY_PAGE},
    {"demo-machine-page-3-max", page_3_max, 0, "page 3 with every value at its maximum",
     DK_STORY_PAGE},
    {"demo-machine-scenario-1-start", scenario_1, 0,
     "scenario, step 1: page 1 as the machine starts, no key yet", DK_STORY_PAGE},
    {"demo-machine-scenario-2-enc-a", scenario_2, 0,
     "scenario, step 2, key ENC A +3: the cutoff turned three steps, its cell selected",
     DK_STORY_PAGE},
    {"demo-machine-scenario-3-enc-b", scenario_3, 0,
     "scenario, step 3, key ENC B +1: the next cell selected by its turn, the decay one step up",
     DK_STORY_PAGE},
    {"demo-machine-scenario-4-src", scenario_4, 0,
     "scenario, step 4, key SRC: page 2, where the selected cell is not shown", DK_STORY_PAGE},
};

const dk_story *dk_stories_scenarios_demo_machine(unsigned *count)
{
    *count = (unsigned)(sizeof demo_machine_stories / sizeof demo_machine_stories[0]);
    return demo_machine_stories;
}
