/* PROTOTYPE (lane/mappings-look, never merged): KEY CAPS. A caller gives the held key and the pressed key; small in a row, large where the keys are the subject. */
#ifndef DK_LOOK_KEY_CAPS_H
#define DK_LOOK_KEY_CAPS_H
#include "base.h"

/* a key cap, 9 rows from y: an outline with a thicker lower edge; returns its width */
static int mk_cap(const dk_canvas *c, int x, int y, const char *s)
{
    int w = mk_w(c, s) + 6;
    c->fill_rect(c, x + 1, y, x + w - 2, y, 1);
    c->fill_rect(c, x, y + 1, x, y + 7, 1);
    c->fill_rect(c, x + w - 1, y + 1, x + w - 1, y + 7, 1);
    c->fill_rect(c, x + 1, y + 7, x + w - 2, y + 8, 1);
    c->text(c, x + 3, y + 1, s);
    return w;
}

/* `hold` + `press` with its text at row y; returns the width; `draw` 0 only measures */
static int key_caps_draw(const dk_canvas *c, int x, int y, const char *hold, const char *press,
                         int draw)
{
    if (draw) {
        int at = x + mk_cap(c, x, y - 1, hold);
        c->text(c, at + 1, y, "+");
        mk_cap(c, at + 7, y - 1, press);
    }
    return mk_w(c, hold) + mk_w(c, press) + 6 + 6 + 7;
}

/* the same in the large font, centred on cx, 19 rows from y */
static void key_caps_draw_large(const dk_canvas *c, int cx, int y, const char *hold,
                                const char *press)
{
    const char *const key[2] = {hold, press};
    int w0 = c->text_width_in(c, DK_FONT_LARGE, hold) + 8,
        w1 = c->text_width_in(c, DK_FONT_LARGE, press) + 8;
    int x = cx - (w0 + w1 + 9) / 2;
    for (int i = 0; i < 2; i++) {
        int w = i ? w1 : w0;
        c->frame_rect(c, x, y, x + w - 1, y + 18, 1);
        c->fill_rect(c, x, y + 18, x + w - 1, y + 18, 1);
        c->text_in(c, x + 4, y - 3, DK_FONT_LARGE, key[i]);
        x += w + 9;
        if (!i)
            c->text(c, x - 7, y + 6, "+");
    }
}

#endif
