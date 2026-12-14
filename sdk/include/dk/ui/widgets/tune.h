/* <dk/ui/widgets/tune.h>: a pitch readout: the tune glyph (`widget/tune`, 17x17: the knob with a detent tick per semitone pair and a mark at 0) at `eighths`, a signed
   number of 1/8 semitone, clamped to +/-24 semitones. Display only; the ring is drawn without a number (the value shows on pressing the encoder or holding the
   page key). A NULL glyph draws nothing. */
#ifndef DK_UI_WIDGETS_TUNE_H
#define DK_UI_WIDGETS_TUNE_H
#include <dk/ui/widgets/value_glyph.h>

static inline void dk_tune_draw(const dk_canvas *c, const dk_glyph *tune, int32_t x, int32_t y,
                                int32_t eighths)
{
    dk_value_glyph_draw(c, tune, x, y, eighths, -192, 192);
}
#endif
