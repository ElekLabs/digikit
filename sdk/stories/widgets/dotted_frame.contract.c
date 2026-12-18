/* The contract story of the dotted frame (<dk/ui/widgets/dotted_frame.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

static void dotted_frame_contract(const dk_canvas *c)
{
    dk_sub_canvas box =
        dk_layout_place(c, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_dotted_frame_draw(&box.canvas, 0, 0, DK_PARAM_KNOB_W, DK_PARAM_KNOB_H);
}

static const dk_story dotted_frame_contract_stories[] = {
    {"dotted-frame-contract", dotted_frame_contract, "dotted_frame", "a 17 x 17 dotted outline",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_dotted_frame_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof dotted_frame_contract_stories / sizeof dotted_frame_contract_stories[0]);
    return dotted_frame_contract_stories;
}
