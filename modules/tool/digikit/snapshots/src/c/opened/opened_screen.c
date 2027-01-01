/* opened_screen: see opened_screen.h. */
#include "opened_screen.h"

uint32_t opened_screen_draw(const dk_canvas *c, const opened_screen *screen)
{
    uint32_t shown = 0;
    if (screen->list) {
        dk_detail_list_advance(c, screen->list, screen->scroll);
        shown = dk_detail_list_draw(c, screen->list);
    } else {
        dk_empty_page_draw(c, 0, screen->empty_words, screen->empty_hint);
    }
    if (screen->filter)
        dk_side_panel_draw(c, screen->filter, 0);
    if (screen->menu)
        dk_side_panel_draw(c, screen->menu, 0);
    return shown;
}
