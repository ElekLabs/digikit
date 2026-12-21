/* The contract story of the value glyph (<dk/ui/widgets/value_glyph.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* four values over the range of the bipolar knob */
static void value_glyph_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    dk_sub_canvas col[4];
    dk_layout_cols(c, 4, 0, col);
    for (int i = 0; i < 4; i++)
        dk_value_glyph_draw(&col[i].canvas, DK_PLACE_CENTER, g, -127 + i * 85, -127, 127);
}

static const dk_story value_glyph_contract_stories[] = {
    {"value-glyph-contract", value_glyph_contract, "value_glyph",
     "four values over the bipolar range", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_value_glyph_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof value_glyph_contract_stories / sizeof value_glyph_contract_stories[0]);
    return value_glyph_contract_stories;
}
