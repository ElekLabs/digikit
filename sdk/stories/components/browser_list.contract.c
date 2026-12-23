/* The contract story of the browser list (<dk/ui/components/browser_list.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* seven items with the first in the block: the rows below fill the box to the screen's bottom, and the last is cut by the bitmap's edge as the firmware cuts it (the canvas contract, <dk/platform/sub_canvas.h>) */
static void browser_list_contract(const dk_canvas *c)
{
    static const dk_browser_item items[] = {
        {"A:001", "ONE", "KICK", 0, 0, 0},  {"A:002", "TWO", "SNRE", 0, 0, 0},
        {"A:003", "THREE", "HAT", 0, 0, 0}, {"A:004", "FOUR", "TOM", 0, 0, 0},
        {"A:005", "FIVE", "CLAP", 0, 0, 0}, {"A:006", "SIX", "RIDE", 0, 0, 0},
        {"A:007", "SEVEN", "BASS", 0, 0, 0}};
    dk_browser_view view = dk_browser_view_make(items, 7);
    dk_browser_list_draw(c, &view, 0);
}

static const dk_story browser_list_contract_stories[] = {
    {"browser-list-contract", browser_list_contract, "browser_list",
     "seven items, the first in the tall block, the last row below cut by the screen bottom",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_browser_list_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof browser_list_contract_stories / sizeof browser_list_contract_stories[0]);
    return browser_list_contract_stories;
}
