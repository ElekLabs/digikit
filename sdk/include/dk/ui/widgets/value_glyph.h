/* <dk/ui/widgets/value_glyph.h>: shows a continuous value as a frame of a value glyph: the one rule that encoder, level and tune share, and the widget a parameter of any
   kind uses with its own skin (any of the multi-frame value glyphs of the set: `widget/knob`, `filter/cutoff`, `env/decay`, `fx/mix`, `tone/drive`, ...).
   The widget draws into the box it is given, with the glyph placed in it by `place` (<dk/ui/layout/align.h>; DK_PLACE_CENTER for the usual centred glyph). The value is limited to
   `min`..`max`; the frame is the one `dk_glyph_frame_at` picks. Display only: bindings decide input. A NULL canvas or glyph draws nothing. */
#ifndef DK_UI_WIDGETS_VALUE_GLYPH_H
#define DK_UI_WIDGETS_VALUE_GLYPH_H
#include <dk/platform/canvas.h>
#include <dk/ui/layout/align.h>

/**
 * Draws `g` at `value` of the range `min`..`max`, placed in `box`.
 * @param box the box to draw in
 * @param place where the glyph sits in the box
 * @param g a glyph of the module's set (`dk_glyphs.h`, e.g. `&dk_glyph_widget_knob`)
 * @param value the value in the units of the range; it is limited to the range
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
