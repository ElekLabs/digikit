/* mapping_fill: see mapping_fill.h. */
#include "mapping_fill.h"

#include <dk/design/screen_icons.h>

#include "empty_picture.h"
#include "mapping_screen.h"

/* The list with the cursor, a note in place of the heading, and the hint. */
static dk_detail_list_view list_view(mapping_page *p, const dk_scroll_text *scroll)
{
    dk_detail_list_view view = mapping_rows_view(&p->rows, mapping_page_cursor(p));
    view.scroll = scroll;
    if (p->note) {
        view.group = mapping_refusal_text(p->note);
        view.icon = &dk_screen_icon_warn;
        view.narrowed = 0;
    }
    if (mapping_page_hints(p))
        view.hint = "LEARN";
    return view;
}

void mapping_fill_draw(const dk_canvas *c, mapping_page *p, dk_scroll_text *scroll)
{
    mapping_screen screen = {0};
    dk_detail_list_view list;
    dk_side_panel_view panel = {0};
    mapping_rows preview;
    screen.scroll = scroll;
    screen.empty_picture = &empty_picture;
    screen.empty_words = p->note ? mapping_refusal_text(p->note) : "NO MAPPINGS";
    panel.open = 1;
    if (p->filter.open) {
        /* the names of the group under the cursor of the filter, with the list's cursor when it is one of them */
        const uint32_t group = group_filter_group(&p->filter);
        mapping_rows_of(&preview, &p->list, group);
        const int32_t row = mapping_rows_of_slot(&preview, p->slot);
        list = mapping_rows_view(&preview, row < 0 ? 0 : (uint32_t)row);
        list.cursor = row < 0 ? list.count : (uint32_t)row;
        list.group = p->filter.item[panel_cursor_at(&p->filter.cursor)];
        list.scroll = scroll;
        panel.side = DK_PANEL_SIDE_LEFT;
        panel.items = p->filter.item;
        panel.count = p->filter.count;
        panel.selected = panel_cursor_at(&p->filter.cursor);
        panel.first = panel_cursor_top(&p->filter.cursor);
        screen.filter = &panel;
        screen.list = &list;
    } else {
        if (!mapping_page_is_empty(p)) {
            list = list_view(p, scroll);
            screen.list = &list;
        }
        if (p->menu.open) {
            panel.side = DK_PANEL_SIDE_RIGHT;
            panel.items = p->menu.item;
            panel.count = p->menu.count;
            panel.selected = panel_cursor_at(&p->menu.cursor);
            screen.menu = &panel;
        }
    }
    const mapping_screen_shown shown = mapping_screen_draw(c, &screen);
    if (shown.list_rows)
        dk_focus_list_shown(&p->focus, p->rows_list, shown.list_rows);
    if (screen.filter && shown.panel_rows)
        panel_cursor_shown(&p->filter.cursor, shown.panel_rows);
}
