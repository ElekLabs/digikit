/* <dk/ui/selection_row.h>: one row of a list: 11 rows high at (x, y), `w` wide, with an optional 9x9 `icon` (NULL: none) and `text` in the small font. The selected
   row is inverted as a whole (the stock selection bar). Text is not shortened and the row does not clip it: it runs past the row's right edge to the canvas edge, so a caller draws
   a list in a box (`dk_canvas_sub`, milestone A; until then `dk_sub_canvas_open`) to cut it at the row. A NULL `icon`, or a canvas without `glyph`, draws a text-only row. The caller
   draws the rows one `DK_SELECTION_ROW_HEIGHT` apart. */
#ifndef DK_UI_SELECTION_ROW_H
#define DK_UI_SELECTION_ROW_H
#include <dk/platform/canvas.h>

enum { DK_SELECTION_ROW_HEIGHT = 11 };

static inline void dk_selection_row_draw(const dk_canvas *c, const dk_glyph *icon, int32_t x,
                                         int32_t y, int32_t w, const char *text, int selected)
{
    int32_t at = x + 3;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text || w < 1)
        return;
    c->fill_rect(x, y, x + w - 1, y + DK_SELECTION_ROW_HEIGHT - 1, 0);
    if (icon && c->glyph) {
        c->glyph(icon, 0, x + 1, y + 1);
        at = x + 12;
    }
    if (text)
        c->text(at, y + 3, text);
    if (selected)
        c->invert_rect(x, y, x + w - 1, y + DK_SELECTION_ROW_HEIGHT - 1);
}
#endif
