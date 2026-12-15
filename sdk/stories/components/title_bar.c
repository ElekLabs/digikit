/* Stories of the title bar component (<dk/ui/components/title_bar.h>). */
#include <dk/ui.h>
#include <dk/ui/components/title_bar.h>
#include "../stories.h"

static void title_bar_short(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "SAMPLES");
}
static void title_bar_empty(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "");
}
static void title_bar_long(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "A TITLE MUCH TOO LONG FOR THE BAR");
}
static void title_bar_contract(const dk_canvas *c)
{
    dk_title_bar_draw(c, 0, "PRESET MANAGER");
    dk_title_bar_draw(c, 20, "SHORT");
}

static const dk_story stories[] = {
    {"title-bar-short", title_bar_short, 0},
    {"title-bar-empty", title_bar_empty, 0},
    {"title-bar-long", title_bar_long, 0},
    {"title-bar-contract", title_bar_contract, "title_bar"},
};

const dk_story *dk_stories_components_title_bar(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
