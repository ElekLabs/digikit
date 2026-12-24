/* Scenarios: a parameter page of cells under key script (script.h). The behaviour is the real CellPage of dkcontrols over its cells (the stock stepped feel), at the story's block clock; the frames
   draw the parameter page component (<dk/ui/components/param_page.h>) from what the page reports. Two scripts: the value peek of a turned cell, which ends after the settle periods, and the page
   change with LEFT and RIGHT over two pages of cells. */
#include <dk/ui/ui.h>
#include "../script.h"
#include "../stories.h"

enum { CELLS_COUNT = 6, CELLS_PER_PAGE = 4, CELLS_PEEK_STEPS = 6, CELLS_PAGING_STEPS = 7 };

static const char *const cells_label[CELLS_COUNT] = {"CUT", "DEC", "PAN", "LEV", "ATK", "REL"};

/* number cells of 0 to 127 at the stepped feel. A resting knob swallows its first event (the 8 counts before a turn), then 6 counts are a step. */
static const dk_cell cells_list[CELLS_COUNT] = {
    {0, 0, 127, 100, DK_FEEL_STEPPED}, {0, 0, 127, 40, DK_FEEL_STEPPED},
    {0, 0, 127, 64, DK_FEEL_STEPPED},  {0, 0, 127, 100, DK_FEEL_STEPPED},
    {0, 0, 127, 10, DK_FEEL_STEPPED},  {0, 0, 127, 20, DK_FEEL_STEPPED}};

static const dk_story_step cells_peek_steps[CELLS_PEEK_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 30, 0}, 0},
    {DK_STEP_ADVANCE, {0, 0, 0, 0, 0}, 2 * DK_BLOCKS_PER_SECOND},
    {DK_STEP_ADVANCE, {0, 0, 0, 0, 0}, 3 * DK_BLOCKS_PER_SECOND},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 0, 0, -18, 0}, 0}};

static const dk_story_step cells_paging_steps[CELLS_PAGING_STEPS] = {
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_RELEASE, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 8, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 24, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_LEFT, DK_STORY_PRESS, 0, 0}, 0},
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_LEFT, DK_STORY_RELEASE, 0, 0}, 0}};

static const dk_story_script cells_peek_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = cells_list,
    .cell_count = CELLS_COUNT,
    .steps = cells_peek_steps,
    .step_count = CELLS_PEEK_STEPS,
};
static const dk_story_script cells_paging_script = {
    .component = DK_SCRIPT_CELLS,
    .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = cells_list,
    .cell_count = CELLS_COUNT,
    .steps = cells_paging_steps,
    .step_count = CELLS_PAGING_STEPS,
};

/* the page the module shows from what the behaviour reports: the four cells of the page, the peeked one selected with its value in place of its label */
static void cells_frame(const dk_canvas *c, const dk_story_script *script, uint32_t n)
{
    dk_story_state state;
    dk_param_cell shown[CELLS_COUNT];
    char text[CELLS_COUNT][12];
    uint32_t first, count = 0;
    dk_story_script_play(script, n, 0, 0, &state);
    first = state.page * CELLS_PER_PAGE;
    for (uint32_t k = first; k < CELLS_COUNT && count < CELLS_PER_PAGE; k++, count++) {
        shown[count] = dk_param_cell_make(cells_label[k], dk_story_glyph("widget/knob"),
                                          state.value[k], 0, 127);
        if (state.peeked == (int32_t)k) {
            dk_story_number_text(text[count], state.value[k]);
            shown[count].value_text = text[count];
            shown[count].selected = 1;
        }
    }
    dk_param_page_draw(c, shown, count, dk_story_glyph("widget/knob"), 0, 0);
}

static void cells_peek_scenario_1(const dk_canvas *c)
{
    cells_frame(c, &cells_peek_script, 0);
}
static void cells_peek_scenario_2(const dk_canvas *c)
{
    cells_frame(c, &cells_peek_script, 2);
}
static void cells_peek_scenario_3(const dk_canvas *c)
{
    cells_frame(c, &cells_peek_script, 3);
}
static void cells_peek_scenario_4(const dk_canvas *c)
{
    cells_frame(c, &cells_peek_script, 4);
}
static void cells_peek_scenario_5(const dk_canvas *c)
{
    cells_frame(c, &cells_peek_script, 6);
}
static void cells_pages_scenario_1(const dk_canvas *c)
{
    cells_frame(c, &cells_paging_script, 0);
}
static void cells_pages_scenario_2(const dk_canvas *c)
{
    cells_frame(c, &cells_paging_script, 1);
}
static void cells_pages_scenario_3(const dk_canvas *c)
{
    cells_frame(c, &cells_paging_script, 3);
}
static void cells_pages_scenario_4(const dk_canvas *c)
{
    cells_frame(c, &cells_paging_script, 5);
}
static void cells_pages_scenario_5(const dk_canvas *c)
{
    cells_frame(c, &cells_paging_script, 6);
}

static const dk_story peek_stories[] = {
    {"cells-peek-scenario-1-start", cells_peek_scenario_1, 0,
     "scenario, step 1: the page as it opens: every cell shows its label", DK_STORY_PAGE},
    {"cells-peek-scenario-2-turn", cells_peek_scenario_2, 0,
     "scenario, step 2, a turn of encoder B, 5 steps: the cell turned last shows its value in place of its label, selected",
     DK_STORY_PAGE},
    {"cells-peek-scenario-3-after-2s", cells_peek_scenario_3, 0,
     "scenario, step 3, 2 s: 2 s after the turn the value is still shown (the turning has not ended)",
     DK_STORY_PAGE},
    {"cells-peek-scenario-4-after-5s", cells_peek_scenario_4, 0,
     "scenario, step 4, 3 s more: 5 s after the turn the turning has ended: the label is back",
     DK_STORY_PAGE},
    {"cells-peek-scenario-5-turn-a", cells_peek_scenario_5, 0,
     "scenario, step 5, encoder A, 3 steps down: another cell turned: its value is shown, the first cell's changed",
     DK_STORY_PAGE},
};

static const dk_story paging_stories[] = {
    {"cells-pages-scenario-1-start", cells_pages_scenario_1, 0,
     "scenario, step 1: page 1: the first four cells", DK_STORY_PAGE},
    {"cells-pages-scenario-2-right", cells_pages_scenario_2, 0,
     "scenario, step 2, key RIGHT: the press of RIGHT moves to the second page: two cells and the placeholders",
     DK_STORY_PAGE},
    {"cells-pages-scenario-3-right-at-end", cells_pages_scenario_3, 0,
     "scenario, step 3, key RIGHT: RIGHT again on the last page is taken and the page stays",
     DK_STORY_PAGE},
    {"cells-pages-scenario-4-turn-b", cells_pages_scenario_4, 0,
     "scenario, step 4, encoder B, 4 steps: a turn on the second page edits its second cell",
     DK_STORY_PAGE},
    {"cells-pages-scenario-5-left", cells_pages_scenario_5, 0,
     "scenario, step 5, key LEFT: LEFT goes back to the first page, the peek of the turned cell ended with the page change",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_scenarios_cells_peek(unsigned *count)
{
    *count = (unsigned)(sizeof peek_stories / sizeof peek_stories[0]);
    return peek_stories;
}

const dk_story *dk_stories_scenarios_cells_pages(unsigned *count)
{
    *count = (unsigned)(sizeof paging_stories / sizeof paging_stories[0]);
    return paging_stories;
}
