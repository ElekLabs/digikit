/* The contract story of the param row (<dk/ui/components/param_row.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* four cells from the box's left edge, the first cut by the screen's left edge (the box is offset on purpose): knob, bipolar knob, selected fader, switch */
static void param_row_contract(const dk_canvas *c)
{
    const dk_param_cell cells[4] = {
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
        {.label = "MODE", .glyph = dk_story_glyph("widget/switch"), .value = 1, .max = 1},
    };
    dk_sub_canvas row = dk_canvas_sub(c, -1, 6, 4 * DK_PARAM_CELL_PITCH, DK_PARAM_CELL_H);
    dk_param_row_draw(&row.canvas, cells, 4, dk_story_glyph("widget/knob"), 0);
}

static const dk_story param_row_contract_stories[] = {
    {"param-row-contract", param_row_contract, "param_row",
     "four cells, the first cut by the screen's left edge (box offset on purpose)", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_param_row_contract(unsigned *count)
{
    *count = (unsigned)(sizeof param_row_contract_stories / sizeof param_row_contract_stories[0]);
    return param_row_contract_stories;
}
