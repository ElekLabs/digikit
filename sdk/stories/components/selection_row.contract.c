/* The contract story of the selection row (<dk/ui/components/selection_row.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { CONTRACT_ROWS = 4 };

/* four rows, the icon rows first and the selected ones second and fourth */
static void selection_row_contract(const dk_canvas *c)
{
    dk_sub_canvas row[CONTRACT_ROWS];
    dk_layout_list_rows(c, dk_selection_row_style_stock().pitch, CONTRACT_ROWS, row);
    dk_selection_row_draw(&row[0].canvas, dk_story_glyph("nav/enter"), "ONE", 0, 0);
    dk_selection_row_draw(&row[1].canvas, dk_story_glyph("nav/enter"), "TWO", 1, 0);
    dk_selection_row_draw(&row[2].canvas, 0, "THREE", 0, 0);
    dk_selection_row_draw(&row[3].canvas, 0, "", 1, 0);
}

static const dk_story selection_row_contract_stories[] = {
    {"selection-row-contract", selection_row_contract, "selection_row",
     "four rows: with and without an icon, selected and not", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_selection_row_contract(unsigned *count)
{
    *count = (unsigned)(sizeof selection_row_contract_stories /
                        sizeof selection_row_contract_stories[0]);
    return selection_row_contract_stories;
}
