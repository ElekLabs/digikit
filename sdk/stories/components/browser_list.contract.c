/* The contract story of the browser list (<dk/ui/components/browser_list.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* three items with the middle one in the block */
static void browser_list_contract(const dk_canvas *c)
{
    static const dk_browser_item items[] = {{"A:001", "ONE", "KICK", 0, 0, 0},
                                            {"A:002", "TWO", "SNRE", 0, 0, 0},
                                            {"A:003", "THREE", "HAT", 0, 0, 0}};
    const dk_browser_view view = {items, 3, 1, 0, 0};
    dk_browser_list_draw(c, &view, 0);
}

static const dk_story browser_list_contract_stories[] = {
    {"browser-list-contract", browser_list_contract, "browser_list",
     "three items, the second in the tall block", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_browser_list_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof browser_list_contract_stories / sizeof browser_list_contract_stories[0]);
    return browser_list_contract_stories;
}
