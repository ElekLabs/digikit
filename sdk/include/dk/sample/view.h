/* Sample page drawing that is not the waveform: the direction/loop mark of the PLAY cell. The waveform with its markers is the component <dk/ui/components/waveform.h>; the zoom and the
 * scroll of its view are dk_sample_viewport_* (<dk/ui/controls/sample_viewport.h>). */
#ifndef DK_SAMPLE_VIEW_H
#define DK_SAMPLE_VIEW_H
#include <dk/page/page.h>
/* Our portable direction/loop mark. Uses only canvas primitives, no stock assets.
   Modes share the sample PLAY convention: REV, REV.L, FWD.L, FWD. */
static inline void dk_sample_view_play_glyph(const dk_canvas *c, int x, int y, unsigned mode)
{
    int forward = mode >= 2;
    c->fill_rect(c, x, y, x + 12, y, 1);
    for (int i = 0; i < 4; i++) {
        int at = forward ? x + 12 - i : x + i;
        c->fill_rect(c, at, y - i, at, y + i, 1);
    }
    if (mode == 1 || mode == 2) {
        c->fill_rect(c, x, y + 6, x + 12, y + 6, 1);
        c->fill_rect(c, x, y + 6, x, y + 10, 1);
        c->fill_rect(c, x + 12, y + 6, x + 12, y + 10, 1);
        c->fill_rect(c, x + 4, y + 10, x + 12, y + 10, 1);
        c->fill_rect(c, x + 2, y + 9, x + 4, y + 11, 1);
    }
}
#endif
