/* The contract story of the search bar (<dk/ui/components/search_bar.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the stock search bar at the bottom of the screen, and the filter bar above it */
static void search_bar_contract(const dk_canvas *c)
{
    const dk_search_bar_style filter = dk_search_bar_style_filter();
    dk_sub_canvas bar =
        dk_layout_place(c, (int32_t)c->width, DK_SEARCH_BAR_H, DK_ALIGN_LEFT, DK_ALIGN_BOTTOM);
    dk_sub_canvas above = dk_canvas_sub(c, 0, (int32_t)c->height - 2 * DK_SEARCH_BAR_H,
                                        (int32_t)c->width, DK_SEARCH_BAR_H);
    dk_search_bar_draw(&bar.canvas, "KICK", 0);
    dk_search_bar_draw(&above.canvas, "MACHINE", &filter);
}

static const dk_story search_bar_contract_stories[] = {
    {"search-bar-contract", search_bar_contract, "search_bar", "the search bar and the filter bar",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_search_bar_contract(unsigned *count)
{
    *count = (unsigned)(sizeof search_bar_contract_stories / sizeof search_bar_contract_stories[0]);
    return search_bar_contract_stories;
}
