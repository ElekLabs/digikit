/* core/ui-components: the PLAY mark of the sample page (<dk/sample/view.h>). The waveform with its markers is waveform.c, peaks.c, range_markers.c and playhead.c; the frames and columns of a window are frame_window.c.
   Linked into the system package and compiled by the host tests; the header keeps the declaration. */
#include <dk/sample/view.h>

/* Our portable direction/loop mark. Uses only canvas primitives, no stock assets.
   Modes share the sample PLAY convention: REV, REV.L, FWD.L, FWD. */
void dk_sample_view_play_glyph(const dk_canvas *c, int x, int y, unsigned mode)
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
