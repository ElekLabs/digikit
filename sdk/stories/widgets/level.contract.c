/* The contract story of the level (<dk/ui/widgets/level.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* four values across the screen, from the first to the last frame */
static void level_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/fader");
    dk_sub_canvas col[4];
    dk_layout_cols(c, 4, 0, col);
    for (unsigned i = 0; i < 4; i++)
        dk_level_draw(&col[i].canvas, DK_PLACE_CENTER, g, i * 42);
}

static const dk_story level_contract_stories[] = {
    {"level-contract", level_contract, "level",
     "four values across the screen, from the first to the last frame", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_level_contract(unsigned *count)
{
    *count = (unsigned)(sizeof level_contract_stories / sizeof level_contract_stories[0]);
    return level_contract_stories;
}
