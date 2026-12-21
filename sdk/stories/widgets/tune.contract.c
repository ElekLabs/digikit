/* The contract story of the tune (<dk/ui/widgets/tune.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* the tune ring over its range: the lowest, a negative, zero, a positive and the highest pitch */
static void tune_showcase(const dk_canvas *c)
{
    static const int32_t eighths[5] = {-192, -56, 0, 20, 192};
    dk_sub_canvas col[5];
    dk_layout_cols(c, 5, 0, col);
    for (unsigned i = 0; i < 5; i++)
        dk_tune_draw(&col[i].canvas, DK_PLACE_CENTER, dk_story_glyph("widget/tune"), eighths[i]);
}

static const dk_story tune_contract_stories[] = {
    {"tune-showcase", tune_showcase, "tune", "the tune ring at -24, -7, 0, +2.5 and +24 semitones",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_tune_contract(unsigned *count)
{
    *count = (unsigned)(sizeof tune_contract_stories / sizeof tune_contract_stories[0]);
    return tune_contract_stories;
}
