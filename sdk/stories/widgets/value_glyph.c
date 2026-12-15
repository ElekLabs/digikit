/* Stories of the value glyph widget (<dk/ui/widgets/value_glyph.h>). */
#include <dk/ui.h>
#include "../outline.h"
#include "../stories.h"

/* four skins of the one widget in four boxes: the cutoff, the decay, the mix and the drive glyph, each at its own value */
static void value_glyph_showcase(const dk_canvas *c)
{
    static const char *ids[4] = {"filter/cutoff", "env/decay", "fx/mix", "tone/drive"};
    static const int32_t values[4] = {20, 60, 90, 120};
    dk_sub_canvas col[4];
    dk_layout_cols(c, 4, 0, col);
    for (unsigned i = 0; i < 4; i++)
        dk_value_glyph_draw(&col[i].canvas, DK_PLACE_CENTER, dk_story_glyph(ids[i]), values[i], 0,
                            127);
}
/* the knob over its range with a value below and above it: both clamp to the end frames */
static void value_glyph_clamp(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    dk_sub_canvas col[3];
    dk_layout_cols(c, 3, 0, col);
    dk_value_glyph_draw(&col[0].canvas, DK_PLACE_CENTER, g, -500, -127, 127);
    dk_value_glyph_draw(&col[1].canvas, DK_PLACE_CENTER, g, 0, -127, 127);
    dk_value_glyph_draw(&col[2].canvas, DK_PLACE_CENTER, g, 500, -127, 127);
}
/* the six places of the widget in a box: the corners and the edges */
static void value_glyph_places(const dk_canvas *c)
{
    static const dk_place places[6] = {DK_PLACE_TOP_LEFT,    DK_PLACE_TOP,
                                       DK_PLACE_TOP_RIGHT,   DK_PLACE_BOTTOM_LEFT,
                                       DK_PLACE_BOTTOM,      DK_PLACE_BOTTOM_RIGHT};
    dk_sub_canvas row[2], cell[3];
    const dk_glyph *g = dk_story_glyph("widget/knob");
    dk_layout_rows(c, 2, 0, row);
    for (unsigned r = 0; r < 2; r++) {
        dk_layout_cols(&row[r].canvas, 3, 0, cell);
        for (unsigned k = 0; k < 3; k++)
            dk_value_glyph_draw(&cell[k].canvas, places[r * 3 + k], g, 64, 0, 127);
    }
}
/* a NULL glyph draws nothing: the box is only marked */
static void value_glyph_null_glyph(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, 19, 19, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, 0);
    dk_value_glyph_draw(&box.canvas, DK_PLACE_CENTER, 0, 0, -127, 127);
}
/* four values over the range of the bipolar knob */
static void value_glyph_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("widget/knob-bipolar");
    dk_sub_canvas col[4];
    dk_layout_cols(c, 4, 0, col);
    for (int i = 0; i < 4; i++)
        dk_value_glyph_draw(&col[i].canvas, DK_PLACE_CENTER, g, -127 + i * 85, -127, 127);
}

static const dk_story value_glyph_stories[] = {
    {"value-glyph-showcase", value_glyph_showcase, 0,
     "four skins of one widget: filter cutoff, envelope decay, effect mix and tone drive, each at its own value"},
    {"value-glyph-clamp", value_glyph_clamp, 0,
     "a value below and above the range clamps to the first and last frame"},
    {"value-glyph-places", value_glyph_places, 0, "the glyph placed at the corners and edges of its box"},
    {"value-glyph-null-glyph", value_glyph_null_glyph, 0, "a NULL glyph draws nothing: only the box is marked"},
    {"value-glyph-contract", value_glyph_contract, "value_glyph",
     "four values over the bipolar range"},
};

const dk_story *dk_stories_widgets_value_glyph(unsigned *count)
{
    *count = (unsigned)(sizeof value_glyph_stories / sizeof value_glyph_stories[0]);
    return value_glyph_stories;
}
