/* The contract story of the slot (<dk/ui/widgets/slot.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* every state, one digit and two, and a slot past 99 (clamps) */
static void slot_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("play/slot");
    dk_sub_canvas row[2], cell[3];
    dk_layout_rows(c, 2, 0, row);
    dk_layout_cols(&row[0].canvas, 3, 0, cell);
    dk_slot_draw(&cell[0].canvas, DK_PLACE_CENTER, g, 0, DK_SLOT_EMPTY, 0);
    dk_slot_draw(&cell[1].canvas, DK_PLACE_CENTER, g, 5, DK_SLOT_READY, 0);
    dk_slot_draw(&cell[2].canvas, DK_PLACE_CENTER, g, 150, DK_SLOT_READY, 0);
    dk_layout_cols(&row[1].canvas, 3, 0, cell);
    dk_slot_draw(&cell[0].canvas, DK_PLACE_CENTER, g, 0, DK_SLOT_LOADING, 0);
    dk_slot_draw(&cell[1].canvas, DK_PLACE_CENTER, g, 7, DK_SLOT_MISSING, 0);
}

static const dk_story slot_contract_stories[] = {
    {"slot-contract", slot_contract, "slot", "every state, one digit and two, and a slot past 99",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_slot_contract(unsigned *count)
{
    *count = (unsigned)(sizeof slot_contract_stories / sizeof slot_contract_stories[0]);
    return slot_contract_stories;
}
