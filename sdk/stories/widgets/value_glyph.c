/* Stories of the value glyph widget (<dk/ui/widgets/value_glyph.h>). */
#include <dk/ui.h>
#include "../stories.h"

static void value_glyph_clamp(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    dk_value_glyph_draw(c, g, 20, 18, -500, -127, 127);
    dk_value_glyph_draw(c, g, 42, 18, 0, -127, 127);
    dk_value_glyph_draw(c, g, 64, 18, 500, -127, 127);
}
static void value_glyph_null_glyph(const dk_canvas *c)
{
    c->frame_rect(c, 39, 17, 57, 35, 1);
    dk_value_glyph_draw(c, 0, 40, 18, 0, -127, 127);
}
static void value_glyph_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    for (int i = 0; i < 4; i++)
        dk_value_glyph_draw(c, g, 3 + i * 24, 18, -127 + i * 85, -127, 127);
}

static const dk_story stories[] = {
    {"value-glyph-clamp", value_glyph_clamp, 0},
    {"value-glyph-null-glyph", value_glyph_null_glyph, 0},
    {"value-glyph-contract", value_glyph_contract, "value_glyph"},
};

const dk_story *dk_stories_widgets_value_glyph(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
