/* The contract story of the scrollbar (<dk/ui/components/scrollbar.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a list: four rows of a selection row with the bar beside them */
static void scrollbar_contract(const dk_canvas *c)
{
    static const char *names[] = {"KICK", "SNARE", "HAT", "CLAP"};
    dk_sub_canvas list, bar, row[4];
    dk_layout_list_area(c, &list, &bar);
    dk_layout_list_rows(&list.canvas, dk_selection_row_style_stock().pitch, 4, row);
    for (int i = 0; i < 4; i++)
        dk_selection_row_draw(&row[i].canvas, 0, names[i], i == 1, 0);
    dk_scrollbar_draw(&bar.canvas, 2, 4, 10, 0);
}

static const dk_story scrollbar_contract_stories[] = {
    {"scrollbar-contract", scrollbar_contract, "scrollbar",
     "four rows of a list with the bar beside them, over the whole screen", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_scrollbar_contract(unsigned *count)
{
    *count = (unsigned)(sizeof scrollbar_contract_stories / sizeof scrollbar_contract_stories[0]);
    return scrollbar_contract_stories;
}
