/* The contract story of the encoder (<dk/ui/widgets/encoder.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../outline.h"
#include "../stories.h"

/* the knob clipped by the canvas on the left and bottom edges (the first and last knob), two whole ones between; the boxes are offset on purpose */
static void encoder_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob");
    dk_sub_canvas first = dk_canvas_sub(c, -8, 18, 17, 17);
    dk_sub_canvas second = dk_canvas_sub(c, 27, 18, 17, 17);
    dk_sub_canvas third = dk_canvas_sub(c, 51, 18, 17, 17);
    dk_sub_canvas last = dk_canvas_sub(c, 75, (int32_t)c->height - 9, 17, 17);
    dk_encoder_draw(&first.canvas, DK_PLACE_CENTER, g, 0);
    dk_encoder_draw(&second.canvas, DK_PLACE_CENTER, g, 42);
    dk_encoder_draw(&third.canvas, DK_PLACE_CENTER, g, 84);
    dk_encoder_draw(&last.canvas, DK_PLACE_CENTER, g, 127);
}

static const dk_story encoder_contract_stories[] = {
    {"encoder-contract", encoder_contract, "encoder",
     "the knob clipped by the canvas on the left and bottom edges, two whole ones between (boxes offset on purpose)",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_encoder_contract(unsigned *count)
{
    *count = (unsigned)(sizeof encoder_contract_stories / sizeof encoder_contract_stories[0]);
    return encoder_contract_stories;
}
