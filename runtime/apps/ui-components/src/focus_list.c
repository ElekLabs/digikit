/* core/ui-components: the browser list of a focus (<dk/ui/components/browser_list.h>, `dk_focus_list_draw`). The list's cursor is the focus's, so these two draws read it and call the plain draws. Linked into
   the system package and compiled by the host stories; see browser_list.c. */
#include "ui_components.h"
#include <dk/ui/components/browser_list.h>

uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const dk_browser_view *rows, const dk_browser_list_style *style)
{
    dk_browser_view v = dk_browser_view_make(0, 0);
    uint32_t shown;
    if (!c || !rows ||
        !dk_ui_style_load(&v, sizeof v, rows, DK_BROWSER_VIEW_SIZE_V1, "browser_view"))
        return 0;
    v.cursor = dk_focus_list_selected(focus, list, rows);
    shown = dk_browser_list_draw(c, &v, style);
    if (shown)
        dk_focus_list_shown(focus, list, shown);
    return shown;
}

void dk_focus_list_advance(const dk_canvas *c, dk_focus *focus, dk_component list,
                           const dk_browser_view *rows, dk_scroll_text *state,
                           const dk_browser_list_style *style)
{
    dk_browser_view v = dk_browser_view_make(0, 0);
    if (!c || !rows ||
        !dk_ui_style_load(&v, sizeof v, rows, DK_BROWSER_VIEW_SIZE_V1, "browser_view"))
        return;
    v.cursor = dk_focus_list_selected(focus, list, rows);
    dk_browser_list_advance(c, &v, state, style);
}
