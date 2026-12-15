/* Stories of the encoder widget (<dk/ui/widgets/encoder.h>). */
#include <dk/ui.h>
#include "../stories.h"

static void encoder_min(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 0);
}
static void encoder_mid(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 64);
}
static void encoder_max(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 127);
}
/* above the range: clamps to the last frame */
static void encoder_clamp(const dk_canvas *c)
{
    dk_encoder_draw(c, dk_story_glyph("widget/knob"), 40, 18, 9999);
}
/* the knob clipped by the canvas on the left and bottom edges (the first and last knob), two whole ones between */
static void encoder_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob");
    dk_encoder_draw(c, g, -8, 18, 0);
    dk_encoder_draw(c, g, 27, 18, 42);
    dk_encoder_draw(c, g, 51, 18, 84);
    dk_encoder_draw(c, g, 75, (int32_t)c->height - 9, 127);
}
/* a NULL glyph draws nothing: the box is only marked */
static void encoder_null_glyph(const dk_canvas *c)
{
    c->frame_rect(c, 39, 17, 57, 35, 1);
    dk_encoder_draw(c, 0, 40, 18, 64);
}

static const dk_story stories[] = {
    {"encoder-min", encoder_min, 0},
    {"encoder-mid", encoder_mid, 0},
    {"encoder-max", encoder_max, 0},
    {"encoder-clamp", encoder_clamp, 0},
    {"encoder-contract", encoder_contract, "encoder"},
    {"encoder-null-glyph", encoder_null_glyph, 0},
};

const dk_story *dk_stories_widgets_encoder(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
