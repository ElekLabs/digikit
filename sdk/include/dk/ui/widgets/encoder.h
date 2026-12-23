/* <dk/ui/widgets/encoder.h>: an encoder readout: the knob glyph (`widget/knob`, 17x17) at a value 0..127 (larger values count as 127), placed in the box it is given. Display only.
   A thin named use of `dk_value_glyph_draw`: it adds the range and nothing else. */
#ifndef DK_UI_WIDGETS_ENCODER_H
#define DK_UI_WIDGETS_ENCODER_H
#include <dk/ui/widgets/value_glyph.h>

/**
 * Draws the knob at `value` of 0..127, placed in `box`.
 * @param box the box to draw in
 * @param place where the knob sits in the box
 * @param knob the knob glyph (`&dk_glyph_widget_knob`)
 * @param value 0..127; larger values count as 127
 */
static inline void dk_encoder_draw(const dk_canvas *box, dk_place place, const dk_glyph *knob,
                                   uint32_t value)
{
    dk_value_glyph_draw(box, place, knob, value > 127 ? 127 : (int32_t)value, 0, 127);
}
#endif
