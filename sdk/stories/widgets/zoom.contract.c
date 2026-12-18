/* The contract story of the zoom (<dk/ui/widgets/zoom.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* four ratios in a grid of two rows and two columns: x1.0, x1.5, x512 and the cap xMAX */
static void zoom_showcase(const dk_canvas *c)
{
    static const uint32_t ratios[4] = {256, 395, 512u * 256, 20000u * 256};
    dk_sub_canvas row[2], cell[2];
    dk_layout_rows(c, 2, 0, row);
    for (unsigned r = 0; r < 2; r++) {
        dk_layout_cols(&row[r].canvas, 2, 0, cell);
        for (unsigned k = 0; k < 2; k++)
            dk_zoom_draw(&cell[k].canvas, DK_PLACE_CENTER, dk_story_glyph("play/zoom"),
                         ratios[r * 2 + k], 0);
    }
}

static const dk_story zoom_contract_stories[] = {
    {"zoom-showcase", zoom_showcase, "zoom",
     "the zoom readout at x1.0, x1.5, x512 and the cap xMAX", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_zoom_contract(unsigned *count)
{
    *count = (unsigned)(sizeof zoom_contract_stories / sizeof zoom_contract_stories[0]);
    return zoom_contract_stories;
}
