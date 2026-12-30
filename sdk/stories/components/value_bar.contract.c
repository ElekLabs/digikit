/* The contract story of the value bar (<dk/ui/components/value_bar.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the bar fills its box: `values` of 127 in four boxes of the stock height one under the other, centred across the screen */
void dk_story_value_bars(const dk_canvas *c, const uint32_t values[DK_STORY_VALUE_BARS],
                         uint32_t max, const dk_value_bar_style *style)
{
    dk_sub_canvas inner = dk_layout_inset(c, 6, 0, 6, 0);
    dk_sub_canvas row[DK_STORY_VALUE_BARS];
    dk_layout_rows(&inner.canvas, DK_STORY_VALUE_BARS, 0, row);
    for (unsigned i = 0; i < DK_STORY_VALUE_BARS; i++) {
        dk_sub_canvas bar = dk_layout_place(&row[i].canvas, (int32_t)row[i].canvas.width,
                                            DK_VALUE_BAR_HEIGHT, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
        dk_value_bar_draw(&bar.canvas, values[i], max, style);
    }
}

/* four bars at four values, in the boxes of four rows */
static void value_bar_contract(const dk_canvas *c)
{
    static const uint32_t values[DK_STORY_VALUE_BARS] = {0, 1, 64, 127};
    dk_story_value_bars(c, values, 127, 0);
}

static const dk_story value_bar_contract_stories[] = {
    {"value-bar-contract", value_bar_contract, "value_bar", "four bars at 0, 1, half and full",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_value_bar_contract(unsigned *count)
{
    *count = (unsigned)(sizeof value_bar_contract_stories / sizeof value_bar_contract_stories[0]);
    return value_bar_contract_stories;
}
