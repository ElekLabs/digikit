/* <dk/ui/widgets/tune.h>: a pitch readout: the tune glyph (`widget/tune`, 17x17: the knob with a detent tick per semitone pair and a mark at 0) at `eighths`, a signed
   number of 1/8 semitone, limited to +/-24 semitones, placed in the box it is given. Display only; the ring is drawn without a number (the value shows on pressing the encoder or
   holding the page key). A NULL glyph draws nothing. A thin named use of `dk_value_glyph_draw`: it adds the range and nothing else. */
#ifndef DK_UI_WIDGETS_TUNE_H
#define DK_UI_WIDGETS_TUNE_H
#include <dk/ui/widgets/value_glyph.h>

/**
 * Draws the tune glyph at `eighths`, placed in `box`.
 * @param box the box to draw in
 * @param place where the glyph sits in the box
 * @param tune the tune glyph (`&dk_glyph_widget_tune`)
 * @param eighths the pitch in 1/8 semitone, -192..192; it is limited to the range
 */
static inline void dk_tune_draw(const dk_canvas *box, dk_place place, const dk_glyph *tune,
                                int32_t eighths)
{
    dk_value_glyph_draw(box, place, tune, eighths, -192, 192);
}
#endif
