/* PROTOTYPE (lane/mappings-look, never merged): STEP HEADER. A caller gives an icon (or none), a few words and the step (0: no squares); over a stock page it takes its header rows. */
#ifndef DK_LOOK_STEP_HEADER_H
#define DK_LOOK_STEP_HEADER_H
#include "base.h"

static void step_header_draw(const dk_canvas *c, const uint16_t *icon, const char *words, int step,
                             int over_page)
{
    c->fill_rect(c, 0, 0, 127, over_page ? 10 : 6, 0);
    if (icon)
        mk_put(c, 2, 1, icon, 7);
    c->text(c, icon ? 13 : 2, over_page ? 2 : 1, words);
    for (int i = 0; step && i < 3; i++) {
        int x = 111 + i * 6, y = over_page ? 3 : 2;
        if (i < step)
            c->fill_rect(c, x, y, x + 3, y + 3, 1);
        else
            c->frame_rect(c, x, y, x + 3, y + 3, 1);
    }
    if (over_page)
        for (int x = 0; x < 128; x += 3)
            c->fill_rect(c, x, 10, x, 10, 1);
}

#endif
