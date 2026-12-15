/* Stories of the encoder widget (<dk/ui/widgets/encoder.h>). */
#include <dk/ui.h>
#include "../outline.h"
#include "../stories.h"

/* the knob at four values of its range, centred in four equal boxes */
static void encoder_showcase(const dk_canvas *c)
{
    static const uint32_t values[4] = {0, 42, 84, 127};
    dk_sub_canvas col[4];
    dk_layout_cols(c, 4, 0, col);
    for (unsigned i = 0; i < 4; i++)
        dk_encoder_draw(&col[i].canvas, DK_PLACE_CENTER, dk_story_glyph("widget/knob"), values[i]);
}
/* above the range: clamps to the last frame */
static void encoder_clamp(const dk_canvas *c)
{
    dk_encoder_draw(c, DK_PLACE_CENTER, dk_story_glyph("widget/knob"), 9999);
}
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
/* a NULL glyph draws nothing: the box is only marked */
static void encoder_null_glyph(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, 19, 19, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, 0);
    dk_encoder_draw(&box.canvas, DK_PLACE_CENTER, 0, 64);
}

static const dk_story encoder_stories[] = {
    {"encoder-showcase", encoder_showcase, 0, "the knob at four values of its range 0..127"},
    {"encoder-clamp", encoder_clamp, 0, "a value above the range clamps to the last frame"},
    {"encoder-contract", encoder_contract, "encoder",
     "the knob clipped by the canvas on the left and bottom edges, two whole ones between (boxes offset on purpose)"},
    {"encoder-null-glyph", encoder_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked"},
};

const dk_story *dk_stories_widgets_encoder(unsigned *count)
{
    *count = (unsigned)(sizeof encoder_stories / sizeof encoder_stories[0]);
    return encoder_stories;
}
