/**
 * @file dk/ui/widgets/encoder.h
 * The encoder widget shows a value from 0 to 127 as a knob.
 *
 * Use it to draw a knob. Give `dk_encoder_draw` the box, the knob glyph and the value. It does not read the encoder.
 */
#ifndef DK_UI_WIDGETS_ENCODER_H
#define DK_UI_WIDGETS_ENCODER_H
#include <dk/ui/widgets/value_glyph.h>

/**
 * Draws the knob at `value`, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph` call draws nothing
 * @param place where the knob stands in the box
 * @param knob the knob glyph, `&dk_glyph_widget_knob`; NULL draws nothing
 * @param value 0 to 127; a larger value counts as 127
 */
static inline void dk_encoder_draw(const dk_canvas *box, dk_place place, const dk_glyph *knob,
                                   uint32_t value)
{
    dk_value_glyph_draw(box, place, knob, value > 127 ? 127 : (int32_t)value, 0, 127);
}
#endif
