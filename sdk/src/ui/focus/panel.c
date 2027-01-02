/* The side panel of a focus (`dk_focus_panel_draw`, draws.h): the panel's cursor and window are the focus's, so this draw reads them and calls the package's panel draw. */
#include "draws.h"
#include <dk/ui/components/side_panel.h>

uint32_t dk_focus_panel_draw(const dk_canvas *c, dk_focus *focus, dk_component panel, uint32_t side,
                             const char *const *items, uint32_t count, const void *style)
{
    dk_side_panel_view view;
    uint32_t shown;
    if (!c || !items)
        return 0;
    view.side = side == 1 ? DK_PANEL_SIDE_RIGHT : DK_PANEL_SIDE_LEFT;
    view.open = 1;
    view.items = items;
    view.count = count;
    view.checked = 0;
    view.first = dk_focus_panel_top(focus, panel);
    view.selected = dk_focus_panel_selected(focus, panel);
    shown = dk_side_panel_draw(c, &view, (const dk_side_panel_style *)style);
    if (shown)
        dk_focus_panel_shown(focus, panel, shown);
    return shown;
}
