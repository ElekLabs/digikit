/* <dk/ui/widgets/level.h>: a level readout as the stock LEV fader: the fader glyph (`widget/fader`, 17x17) at a value 0..127 (larger values clamp). Display only:
   a level readout does not bind an encoder. */
#ifndef DK_UI_WIDGETS_LEVEL_H
#define DK_UI_WIDGETS_LEVEL_H
#include <dk/ui/widgets/value_glyph.h>

static inline void dk_level_draw(const dk_canvas *c, const dk_glyph *fader, int32_t x, int32_t y,
                                 uint32_t value)
{
    dk_value_glyph_draw(c, fader, x, y, value > 127 ? 127 : (int32_t)value, 0, 127);
}
#endif
