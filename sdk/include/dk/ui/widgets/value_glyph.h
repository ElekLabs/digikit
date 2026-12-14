/* <dk/ui/widgets/value_glyph.h>: draws one frame of a value glyph for a value of a range: the one rule that encoder, level and tune share.
   `g` is a glyph of the module's set (`dk_glyphs.h`, e.g. `&dk_glyph_widget_knob`). The value clamps to `min`..`max`; the frame is the one
   `dk_glyph_frame_at` picks. `x` and `y` are the top-left pixel of the glyph. Display only: bindings decide input. A NULL canvas or glyph draws nothing. */
#ifndef DK_UI_WIDGETS_VALUE_GLYPH_H
#define DK_UI_WIDGETS_VALUE_GLYPH_H
#include <dk/platform/canvas.h>

static inline void dk_value_glyph_draw(const dk_canvas *c, const dk_glyph *g, int32_t x, int32_t y,
                                       int32_t value, int32_t min, int32_t max)
{
    if (!c || !c->glyph || !g)
        return;
    if (value < min)
        value = min;
    if (value > max)
        value = max;
    c->glyph(c, g, dk_glyph_frame_at(g, value, min, max), x, y);
}
#endif
