/* Stories of the value bar component (<dk/ui/components/value_bar.h>). The value bar is digikit's own (the stock UI draws its bars in their own screens): its style is a digikit choice. */
#include <dk/ui.h>
#include "../stories.h"

enum { BARS = 4 };

/* the bar fills its box: `values` of 127 in four boxes of the stock height one under the other, centred across the screen */
static void bars(const dk_canvas *c, const uint32_t values[BARS], uint32_t max, const dk_value_bar_style *style)
{
    dk_sub_canvas inner = dk_layout_inset(c, 6, 0, 6, 0);
    dk_sub_canvas row[BARS];
    dk_layout_rows(&inner.canvas, BARS, 0, row);
    for (unsigned i = 0; i < BARS; i++) {
        dk_sub_canvas bar = dk_layout_place(&row[i].canvas, (int32_t)row[i].canvas.width, DK_VALUE_BAR_HEIGHT,
                                            DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
        dk_value_bar_draw(&bar.canvas, values[i], max, style);
    }
}
/* the bar empty, at its first step, half and full */
static void value_bar_showcase(const dk_canvas *c)
{
    static const uint32_t values[BARS] = {0, 1, 64, 127};
    bars(c, values, 127, 0);
}
/* a value above the maximum clamps */
static void value_bar_over(const dk_canvas *c)
{
    static const uint32_t values[BARS] = {500, 127, 7, 0};
    bars(c, values, 127, 0);
}
/* the style: a two pixel frame */
static void value_bar_style(const dk_canvas *c)
{
    static const uint32_t values[BARS] = {0, 32, 64, 127};
    dk_value_bar_style style = dk_value_bar_style_stock();
    style.inset = 2;
    bars(c, values, 127, &style);
}
/* four bars at four values, in the boxes of four rows */
static void value_bar_contract(const dk_canvas *c)
{
    static const uint32_t values[BARS] = {0, 1, 64, 127};
    bars(c, values, 127, 0);
}

static const dk_story value_bar_stories[] = {
    {"value-bar-showcase", value_bar_showcase, 0, "the bar fills its box: empty, one step, half and full"},
    {"value-bar-over", value_bar_over, 0, "a value above the maximum clamps to a full bar"},
    {"value-bar-style", value_bar_style, 0, "a style: a two pixel frame"},
    {"value-bar-contract", value_bar_contract, "value_bar", "four bars at 0, 1, half and full"},
};

const dk_story *dk_stories_components_value_bar(unsigned *count)
{
    *count = (unsigned)(sizeof value_bar_stories / sizeof value_bar_stories[0]);
    return value_bar_stories;
}
