/* Stories of the value bar component (<dk/ui/components/value_bar.h>). */
#include <dk/ui.h>
#include <dk/ui/components/value_bar.h>
#include "../stories.h"

static void value_bar_empty(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 0, 127);
}
static void value_bar_half(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 64, 127);
}
static void value_bar_full(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 127, 127);
}
static void value_bar_over(const dk_canvas *c)
{
    dk_value_bar_draw(c, 20, 22, 60, 500, 127);
}
static void value_bar_contract(const dk_canvas *c)
{
    dk_value_bar_draw(c, 4, 6, 90, 0, 127);
    dk_value_bar_draw(c, 4, 18, 90, 1, 127);
    dk_value_bar_draw(c, 4, 30, 90, 64, 127);
    dk_value_bar_draw(c, 4, 42, 90, 127, 127);
}

static const dk_story stories[] = {
    {"value-bar-empty", value_bar_empty, 0},
    {"value-bar-half", value_bar_half, 0},
    {"value-bar-full", value_bar_full, 0},
    {"value-bar-over", value_bar_over, 0},
    {"value-bar-contract", value_bar_contract, "value_bar"},
};

const dk_story *dk_stories_components_value_bar(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
