/* <dk/ui/widgets/level.h>: a level readout as the stock LEV fader: the fader glyph (`widget/fader`, 17x17) at a value 0..127 (larger values count as 127), placed in the box it is given.
   Display only: a level readout does not bind an encoder. A thin named use of `dk_value_glyph_draw`: it adds the range and nothing else. */
#ifndef DK_UI_WIDGETS_LEVEL_H
#define DK_UI_WIDGETS_LEVEL_H
#include <dk/ui/widgets/value_glyph.h>

/**
 * Draws the fader at `value` of 0..127, placed in `box`.
 * @param box the box to draw in
 * @param place where the fader sits in the box
 * @param fader the fader glyph (`&dk_glyph_widget_fader`)
 * @param value 0..127; larger values count as 127
 */
static inline void dk_level_draw(const dk_canvas *box, dk_place place, const dk_glyph *fader,
                                 uint32_t value)
{
    dk_value_glyph_draw(box, place, fader, value > 127 ? 127 : (int32_t)value, 0, 127);
}
#endif
