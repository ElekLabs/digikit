/* The contract story of the check list (<dk/ui/components/check_list.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* four compact rows: checked and unchecked, the second and fourth selected */
static void check_list_contract(const dk_canvas *c)
{
    dk_sub_canvas row[4];
    dk_layout_list_rows(c, DK_LIST_COMPACT_PITCH, 4, row);
    dk_check_list_draw(&row[0].canvas, 1, "ONE", 0, 0);
    dk_check_list_draw(&row[1].canvas, 1, "TWO", 1, 0);
    dk_check_list_draw(&row[2].canvas, 0, "THREE", 0, 0);
    dk_check_list_draw(&row[3].canvas, 0, "FOUR", 1, 0);
}

static const dk_story check_list_contract_stories[] = {
    {"check-list-contract", check_list_contract, "check_list",
     "four rows: checked and unchecked, selected and not", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_check_list_contract(unsigned *count)
{
    *count = (unsigned)(sizeof check_list_contract_stories / sizeof check_list_contract_stories[0]);
    return check_list_contract_stories;
}
