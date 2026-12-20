/* Stories of the value bar component (<dk/ui/components/value_bar.h>). The value bar is digikit's own (the stock UI draws its bars in their own screens): its style is a digikit choice. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the bar empty, at its first step, half and full */
static void value_bar_showcase(const dk_canvas *c)
{
    static const uint32_t values[DK_STORY_VALUE_BARS] = {0, 1, 64, 127};
    dk_story_value_bars(c, values, 127, 0);
}
/* a value above the maximum clamps */
static void value_bar_over(const dk_canvas *c)
{
    static const uint32_t values[DK_STORY_VALUE_BARS] = {500, 127, 7, 0};
    dk_story_value_bars(c, values, 127, 0);
}
/* the style: a two pixel frame */
static void value_bar_style(const dk_canvas *c)
{
    static const uint32_t values[DK_STORY_VALUE_BARS] = {0, 32, 64, 127};
    dk_value_bar_style style = dk_value_bar_style_stock();
    style.inset = 2;
    dk_story_value_bars(c, values, 127, &style);
}

static const dk_story value_bar_stories[] = {
    {"value-bar-showcase", value_bar_showcase, 0,
     "the bar fills its box: empty, one step, half and full", DK_STORY_PAGE},
    {"value-bar-over", value_bar_over, 0, "a value above the maximum clamps to a full bar",
     DK_STORY_PAGE},
    {"value-bar-style", value_bar_style, 0, "a style: a two pixel frame", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_value_bar(unsigned *count)
{
    *count = (unsigned)(sizeof value_bar_stories / sizeof value_bar_stories[0]);
    return value_bar_stories;
}
