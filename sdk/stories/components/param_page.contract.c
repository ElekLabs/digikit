/* The contract story of the param page (<dk/ui/components/param_page.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the stock grid with four parameters, the last unavailable, the other four cells empty: the first column is cut by the canvas's left edge, as the stock page's is */
static void param_page_contract(const dk_canvas *c)
{
    dk_param_cell cells[4] = {
        {.label = "CUTOFF", .glyph = dk_story_glyph("widget/knob"), .value = 40, .max = 127},
        {.label = "PAN",
         .glyph = dk_story_glyph("widget/knob-bipolar"),
         .value = -20,
         .min = -64,
         .max = 63},
        {.label = "LEVEL",
         .value_text = "-6.0DB",
         .glyph = dk_story_glyph("widget/fader"),
         .value = 100,
         .max = 127,
         .selected = 1},
        {.label = "MODE", .state = DK_CELL_UNAVAILABLE},
    };
    dk_param_page_draw(c, cells, 4, dk_story_glyph("widget/knob"), 0, 0);
}

static const dk_story param_page_contract_stories[] = {
    {"param-page-contract", param_page_contract, "param_page",
     "the stock 4 x 2 grid: three parameters, an unavailable cell and four empty placeholders",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_param_page_contract(unsigned *count)
{
    *count = (unsigned)(sizeof param_page_contract_stories / sizeof param_page_contract_stories[0]);
    return param_page_contract_stories;
}
