/* The contract story of the side panel (<dk/ui/components/side_panel.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a left panel of three check rows with the second selected, over nothing */
static void side_panel_contract(const dk_canvas *c)
{
    static const char *const items[] = {"ONE", "TWO", "THREE"};
    static const uint8_t checked[] = {1, 0, 1};
    const dk_side_panel_view view = {DK_PANEL_SIDE_LEFT, 1, items, 3, checked, 0, 1};
    const dk_side_panel_view tab = {DK_PANEL_SIDE_RIGHT, 0, 0, 0, 0, 0, 0};
    dk_side_panel_draw(c, &view, 0);
    dk_side_panel_draw(c, &tab, 0);
}

static const dk_story side_panel_contract_stories[] = {
    {"side-panel-contract", side_panel_contract, "side_panel",
     "an open left panel of check rows and a closed right tab", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_side_panel_contract(unsigned *count)
{
    *count = (unsigned)(sizeof side_panel_contract_stories / sizeof side_panel_contract_stories[0]);
    return side_panel_contract_stories;
}
