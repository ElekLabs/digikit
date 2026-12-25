/**
 * @file dk/ui/widgets/tune.h
 * The tune widget shows a pitch as a knob with marks, from -24 to +24 semitones.
 *
 * Use it for a tune parameter. Give `dk_tune_draw` the box, the tune glyph and the pitch in eighths of a semitone. It shows no number.
 */
#ifndef DK_UI_WIDGETS_TUNE_H
#define DK_UI_WIDGETS_TUNE_H
#include <dk/ui/widgets/value_glyph.h>

/**
 * Draws the tune glyph for `eighths`, in the box `box`.
 * @param box the box to draw in; NULL or a canvas without a `glyph` call draws nothing
 * @param place where the glyph stands in the box
 * @param tune the tune glyph, `&dk_glyph_widget_tune`; NULL draws nothing
 * @param eighths the pitch in eighths of a semitone, -192 to 192; a value outside counts as the nearest end
 */
static inline void dk_tune_draw(const dk_canvas *box, dk_place place, const dk_glyph *tune,
                                int32_t eighths)
{
    dk_value_glyph_draw(box, place, tune, eighths, -192, 192);
}
#endif
