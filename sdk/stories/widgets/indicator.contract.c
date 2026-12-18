/* The contract story of the indicator (<dk/ui/widgets/indicator.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the spinner over a full turn and the progress over its range */
static void indicator_contract(const dk_canvas *c)
{
    dk_sub_canvas row[2], col[8];
    dk_layout_rows(c, 2, 0, row);
    dk_layout_cols(&row[0].canvas, 8, 0, col);
    for (unsigned k = 0; k < 8; k++)
        dk_indicator_draw(&col[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/busy"), k, 7);
    dk_layout_cols(&row[1].canvas, 8, 0, col);
    for (unsigned k = 0; k < 8; k++)
        dk_indicator_draw(&col[k].canvas, DK_PLACE_CENTER, dk_story_glyph("status/progress"),
                          k * 12 / 7, 12);
}

static const dk_story indicator_contract_stories[] = {
    {"indicator-contract", indicator_contract, "indicator",
     "the spinner over a full turn and the progress over its range", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_indicator_contract(unsigned *count)
{
    *count = (unsigned)(sizeof indicator_contract_stories / sizeof indicator_contract_stories[0]);
    return indicator_contract_stories;
}
