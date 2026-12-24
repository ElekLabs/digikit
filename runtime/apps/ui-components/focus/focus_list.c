/* core/ui-components: the browser list of a focus (<dk/ui/components/browser_list.h>, `dk_focus_list_draw`). The list's cursor is the focus's, so this draw reads it and calls the plain draw. Linked into
   the system package and compiled by the host stories; see browser_list.c. */
#include "../src/ui_components.h"
#include <dk/ui/components/browser_list.h>
#include <dk/ui/controls/focus.h>

/** The rows the box of a list holds, which the focus keeps for the page of a FUNC move: called by the list's draw on every frame (package-internal: it is not an import of a module). */
void dk_focus_list_shown(dk_focus *focus, dk_component list, uint32_t rows);

uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const dk_browser_view *rows, const dk_browser_list_style *style)
{
    dk_browser_list_style s;
    dk_browser_view v;
    uint32_t shown;
    if (!c || !rows || !dk_browser_list_resolve(rows, &v, style, &s))
        return 0;
    v.cursor = dk_focus_list_selected(focus, list, rows);
    shown = dk_browser_list_draw_resolved(c, &v, &s);
    if (shown)
        dk_focus_list_shown(focus, list, shown);
    return shown;
}
