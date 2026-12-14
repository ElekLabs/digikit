/* <dk/ui/widgets/encoder.h>: an encoder readout: the knob glyph (`widget/knob`, 17x17) at a value 0..127 (larger values clamp). Display only. */
#ifndef DK_UI_WIDGETS_ENCODER_H
#define DK_UI_WIDGETS_ENCODER_H
#include <dk/ui/widgets/value_glyph.h>

static inline void dk_encoder_draw(const dk_canvas *c, const dk_glyph *knob, int32_t x, int32_t y,
                                   uint32_t value)
{
    dk_value_glyph_draw(c, knob, x, y, value > 127 ? 127 : (int32_t)value, 0, 127);
}
#endif
