/* The browser list of a focus (`dk_focus_list_draw`, <dk/ui/controls/focus.h>): the list's cursor is the focus's, so this draw reads it and calls the package's list draw. A module that draws it links this. */
#include "../browser_view.h"
#include <dk/ui/controls/focus.h>

uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const dk_browser_view *rows, const dk_browser_list_style *style)
{
    dk_browser_list_style s;
    dk_browser_view v;
    uint32_t shown;
    if (!c || !rows || !dk_browser_list_resolve(rows, &v, style, &s))
        return 0;
    v.cursor = dk_focus_list_selected(focus, list, rows);
    shown = dk_browser_list_draw(c, &v, &s);
    if (shown)
        dk_focus_list_shown(focus, list, shown);
    return shown;
}
