/* Stories of the scrollbar component (<dk/ui/components/scrollbar.h>). */
#include <dk/ui.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/components/value_bar.h>
#include "../stories.h"

static void scrollbar_top(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 0, 4, 12);
}
static void scrollbar_middle(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 4, 4, 12);
}
static void scrollbar_bottom(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 99, 4, 12);
}
static void scrollbar_nothing(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 0, 4, 4);
}
/* h below 5: nothing; h of 5: the smallest bar */
static void scrollbar_short(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 80, 4, 4, 0, 4, 12);
    dk_scrollbar_draw(c, 90, 4, 5, 1, 4, 12);
}
/* visible 0: the thumb is its one-row minimum at the offset */
static void scrollbar_no_visible(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 6, 0, 12);
}
static void scrollbar_tiny_thumb(const dk_canvas *c)
{
    dk_scrollbar_draw(c, 90, 4, 44, 300, 1, 1000);
}
/* a list: four rows of a selection row with the bar beside them */
static void scrollbar_contract(const dk_canvas *c)
{
    static const char *names[] = {"KICK", "SNARE", "HAT", "CLAP"};
    for (int i = 0; i < 4; i++)
        dk_selection_row_draw(c, 0, 0, i * 11, 92, names[i], i == 1);
    dk_scrollbar_draw(c, 95, 0, 44, 2, 4, 10);
    dk_value_bar_draw(c, 0, 46, 60, 30, 100);
}

static const dk_story stories[] = {
    {"scrollbar-top", scrollbar_top, 0},
    {"scrollbar-middle", scrollbar_middle, 0},
    {"scrollbar-bottom", scrollbar_bottom, 0},
    {"scrollbar-nothing", scrollbar_nothing, 0},
    {"scrollbar-short", scrollbar_short, 0},
    {"scrollbar-no-visible", scrollbar_no_visible, 0},
    {"scrollbar-tiny-thumb", scrollbar_tiny_thumb, 0},
    {"scrollbar-contract", scrollbar_contract, "scrollbar"},
};

const dk_story *dk_stories_components_scrollbar(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
