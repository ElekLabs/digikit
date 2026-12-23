/* core/ui-components: the playhead line of the waveform (<dk/ui/widgets/playhead.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/widgets/playhead.h>

void dk_playhead_style_stock(dk_playhead_style *out)
{
    out->size = (uint32_t)sizeof(dk_playhead_style);
    out->width = DK_PLAYHEAD_WIDTH;
}

void dk_playhead_draw(const dk_canvas *c, const dk_frame_window *window, uint32_t frame,
                      const dk_playhead_style *style)
{
    dk_playhead_style stock;
    int32_t x, x1;
    if (!c || !window || !c->invert_rect || window->columns < 2 || !c->height ||
        !dk_frame_window_contains(window, frame))
        return;
    dk_playhead_style_stock(&stock);
    if (style &&
        !dk_ui_style_load(&stock, sizeof stock, style, DK_PLAYHEAD_STYLE_SIZE_V1, "playhead_style"))
        return;
    x = dk_frame_window_column(window, frame);
    x1 = x + stock.width - 1;
    if (x1 > (int32_t)window->columns - 1)
        x1 = (int32_t)window->columns - 1;
    c->invert_rect(c, x, 0, x1, (int32_t)c->height - 1);
}
