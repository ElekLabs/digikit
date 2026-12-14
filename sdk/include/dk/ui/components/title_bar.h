/* <dk/ui/components/title_bar.h>: the title bar of a screen: a lit bar across the full width of the canvas (it takes no x or width), DK_STRIP_TITLE_H rows high from `y` (the stock title: 7 rows and the separator, <dk/ui/metrics/strips.h>), with `text` in the small font cut out of it (inverted),
   from x 2. Long text runs to the canvas edge and is clipped there. The caller starts the content below `y + DK_STRIP_TITLE_H`. */
#ifndef DK_UI_COMPONENTS_TITLE_BAR_H
#define DK_UI_COMPONENTS_TITLE_BAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/strips.h>

static inline void dk_title_bar_draw(const dk_canvas *c, int32_t y, const char *text)
{
    if (!c || !c->fill_rect || !c->invert_rect || !c->text)
        return;
    c->fill_rect(c, 0, y, (int32_t)c->width - 1, y + DK_STRIP_TITLE_H - 1, 0);
    if (text)
        c->text(c, 2, y + 1, text);
    c->invert_rect(c, 0, y, (int32_t)c->width - 1, y + DK_STRIP_TITLE_H - 1);
}
#endif
