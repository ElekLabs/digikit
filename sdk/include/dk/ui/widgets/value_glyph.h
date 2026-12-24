/**
 * @file dk/ui/widgets/value_glyph.h
 * A value glyph widget shows a value as one frame of a glyph, for example a knob or a filter curve.
 *
 * Use it for a parameter with a glyph of more than one frame. Give `dk_value_glyph_draw` the box, the glyph, the value and its range. It only draws.
 */
#ifndef DK_UI_WIDGETS_VALUE_GLYPH_H
#define DK_UI_WIDGETS_VALUE_GLYPH_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>

/**
 * Draws the frame of `g` for `value`, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph` call draws nothing
 * @param place where the glyph stands in the box
 * @param g a glyph of your module, for example `&dk_glyph_widget_knob`; NULL draws nothing
 * @param value the value; a value outside the range counts as the nearest end
 * @param min the value of the first frame
 * @param max the value of the last frame
 */
static inline void dk_value_glyph_draw(const dk_canvas *box, dk_place place, const dk_glyph *g,
                                       int32_t value, int32_t min, int32_t max)
{
    dk_sub_canvas at;
    if (!box || !box->glyph || !g)
        return;
    if (value < min)
        value = min;
    if (value > max)
        value = max;
    at = dk_layout_place_at(box, g->w, g->h, place);
    box->glyph(box, g, dk_glyph_frame_at(g, value, min, max), at.x, at.y);
}
#endif
