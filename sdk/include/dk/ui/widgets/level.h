/**
 * @file dk/ui/widgets/level.h
 * The level widget shows a value from 0 to 127 as a fader.
 *
 * Use it to show a level that the user cannot change here. Give `dk_level_draw` the box, the fader glyph and the value.
 */
#ifndef DK_UI_WIDGETS_LEVEL_H
#define DK_UI_WIDGETS_LEVEL_H
#include <dk/ui/widgets/value_glyph.h>

/**
 * Draws the fader at `value`, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph` call draws nothing
 * @param place where the fader stands in the box
 * @param fader the fader glyph, `&dk_glyph_widget_fader`; NULL draws nothing
 * @param value 0 to 127; a larger value counts as 127
 */
static inline void dk_level_draw(const dk_canvas *box, dk_place place, const dk_glyph *fader,
                                 uint32_t value)
{
    dk_value_glyph_draw(box, place, fader, value > 127 ? 127 : (int32_t)value, 0, 127);
}
#endif
