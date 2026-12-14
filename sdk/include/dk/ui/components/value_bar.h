/* <dk/ui/components/value_bar.h>: a horizontal bar for a value 0..`max`: a one-pixel frame `w` wide and 7 rows high at (x, y) with the inside filled from the left in proportion
   (the inside is `w - 2` pixels: 0 shows none, `max` fills it). A value above `max` clamps; `max` of 0 draws the empty frame; `w` below 3 draws nothing. */
#ifndef DK_UI_COMPONENTS_VALUE_BAR_H
#define DK_UI_COMPONENTS_VALUE_BAR_H
#include <dk/platform/canvas.h>

enum { DK_VALUE_BAR_HEIGHT = 7 };

static inline void dk_value_bar_draw(const dk_canvas *c, int32_t x, int32_t y, int32_t w,
                                     uint32_t value, uint32_t max)
{
    uint32_t inner, fill;
    if (!c || !c->fill_rect || !c->frame_rect || w < 3)
        return;
    c->fill_rect(c, x, y, x + w - 1, y + DK_VALUE_BAR_HEIGHT - 1, 0);
    c->frame_rect(c, x, y, x + w - 1, y + DK_VALUE_BAR_HEIGHT - 1, 1);
    inner = (uint32_t)w - 2;
    if (value > max)
        value = max;
    fill = max ? (uint32_t)(((uint64_t)value * inner + max / 2) / max) : 0;
    if (fill)
        c->fill_rect(c, x + 1, y + 1, x + 1 + (int32_t)fill - 1, y + DK_VALUE_BAR_HEIGHT - 2, 1);
}
#endif
