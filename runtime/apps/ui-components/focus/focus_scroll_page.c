/* core/ui-components: the text page of a focus (<dk/ui/controls/focus.h>, `dk_focus_scroll_page_draw`). The scroll component keeps the first row, so this draw reads it and calls the page draw. Linked into
   the system package and compiled by the host stories; see src/scroll_page.c. */
#include "focus_internal.h"
#include "../src/scroll_page.h"

enum { FOCUS_PAGE_PITCH = 8 };

uint32_t dk_focus_scroll_page_draw(const dk_canvas *c, dk_focus *focus, dk_component scroll,
                                   const dk_page_lines *lines)
{
    uint32_t fit;
    if (!c || !lines || !c->fill_rect || !c->text || !c->text_width || c->width < 1)
        return 0;
    fit = c->height / FOCUS_PAGE_PITCH;
    dk_focus_scroll_set(focus, scroll, dk_scroll_page_rows(c, lines), fit);
    return dk_scroll_page_draw(c, lines, dk_focus_scroll_top(focus, scroll));
}
