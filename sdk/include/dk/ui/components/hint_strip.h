/* <dk/ui/components/hint_strip.h>: the strip at the bottom of a screen, across the full width of the canvas (it takes no position): a dotted rule and one line of `text` in the small font, centred, DK_STRIP_HINT_H rows high at the bottom of the canvas
   (the rule at height - DK_STRIP_HINT_H, the text box at height - 7; <dk/ui/metrics/strips.h>). Text wider than the canvas starts at x 0 and is clipped at the right edge. */
#ifndef DK_UI_COMPONENTS_HINT_STRIP_H
#define DK_UI_COMPONENTS_HINT_STRIP_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/strips.h>

static inline void dk_hint_strip_draw(const dk_canvas *c, const char *text)
{
    int32_t top, width, left;
    if (!c || !c->fill_rect || !c->text || !c->text_width || c->height < DK_STRIP_HINT_H)
        return;
    top = (int32_t)c->height - DK_STRIP_HINT_H;
    c->fill_rect(c, 0, top, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    for (int32_t x = 0; x < (int32_t)c->width; x += 2)
        c->fill_rect(c, x, top, x, top, 1);
    if (!text)
        return;
    width = c->text_width(c, text);
    left = ((int32_t)c->width - width) / 2;
    c->text(c, left < 0 ? 0 : left, top + 1, text);
}
#endif
