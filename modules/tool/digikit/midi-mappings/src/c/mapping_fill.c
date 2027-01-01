/* mapping_fill: see mapping_fill.h. */
#include "mapping_fill.h"

#include <dk/design/screen_icons.h>

#include "empty_picture.h"
#include "mapping_screen.h"

/* the most entries that the filter panel shows at a time */
#define PANEL_ROWS_MAX 8

/* The list with the cursor, a refusal in place of the heading, and the hint. */
static dk_detail_list_view list_view(mapping_page *p, const dk_scroll_text *scroll)
{
    dk_detail_list_view view = mapping_rows_view(&p->rows, mapping_page_cursor(p));
    const mapping_refusal refusal = mapping_page_refusal(p);
    view.scroll = scroll;
    if (refusal) {
        view.group = mapping_refusal_text(refusal);
        view.icon = &dk_screen_icon_warn;
        view.narrowed = 0;
    }
    if (mapping_page_hints(p))
        view.hint = "LEARN";
    return view;
}

/* The filter and the names beside it. The texts of the entries that show are built here, into buffers of the draw. */
static void draw_filter(const dk_canvas *c, mapping_page *p, dk_scroll_text *scroll)
{
    char text[PANEL_ROWS_MAX][MAPPING_TEXT_BYTES], heading[MAPPING_TEXT_BYTES];
    const char *item[GROUP_FILTER_MAX] = {0};
    group_filter *f = &p->filter;
    mapping_screen screen = {0};
    dk_side_panel_view panel = {0};
    mapping_rows preview;

    panel.side = DK_PANEL_SIDE_LEFT;
    panel.open = 1;
    panel.items = item;
    panel.count = f->count;
    panel.selected = panel_cursor_at(&f->cursor);
    panel.first = panel_cursor_top(&f->cursor);
    for (uint32_t i = 0; i < PANEL_ROWS_MAX && panel.first + i < f->count; i++) {
        group_filter_text(f, panel.first + i, p->list.actions, text[i]);
        item[panel.first + i] = text[i];
    }
    /* the names of the group under the cursor of the filter, with the list's cursor when it is one of them */
    mapping_rows_of(&preview, &p->list, group_filter_group(f));
    const int32_t row = mapping_rows_of_slot(&preview, p->slot);
    dk_detail_list_view names = mapping_rows_view(&preview, row < 0 ? 0 : (uint32_t)row);
    names.cursor = row < 0 ? names.count : (uint32_t)row;
    group_filter_text(f, panel.selected, p->list.actions, heading);
    names.group = heading;
    names.scroll = scroll;

    screen.scroll = scroll;
    screen.filter = &panel;
    screen.list = &names;
    const mapping_screen_shown shown = mapping_screen_draw(c, &screen);
    if (shown.panel_rows)
        panel_cursor_shown(&f->cursor, shown.panel_rows);
}

/* The actions that LEARN ACTION offers, or the words of none. */
static void draw_picker(const dk_canvas *c, mapping_page *p, dk_scroll_text *scroll)
{
    mapping_screen screen = {0};
    dk_detail_list_view actions;
    screen.scroll = scroll;
    screen.empty_words = "NO ACTIONS";
    if (p->actions.count) {
        actions = action_picker_view(&p->picker);
        actions.scroll = scroll;
        screen.list = &actions;
    }
    const mapping_screen_shown shown = mapping_screen_draw(c, &screen);
    if (shown.list_rows)
        action_picker_shown(&p->picker, shown.list_rows);
}

void mapping_fill_draw(const dk_canvas *c, mapping_page *p, dk_scroll_text *scroll)
{
    if (p->picker.open) {
        draw_picker(c, p, scroll);
        return;
    }
    if (p->filter.open) {
        draw_filter(c, p, scroll);
        return;
    }
    mapping_screen screen = {0};
    dk_detail_list_view list;
    dk_side_panel_view panel = {0};
    const mapping_refusal refusal = mapping_page_refusal(p);
    screen.scroll = scroll;
    screen.empty_picture = &empty_picture;
    screen.empty_words = refusal ? mapping_refusal_text(refusal) : "NO MAPPINGS";
    /* a list that cannot be read cannot learn either */
    screen.empty_hint = p->list.failed ? 0 : "LEARN";
    if (!mapping_page_is_empty(p)) {
        list = list_view(p, scroll);
        screen.list = &list;
    }
    if (p->menu.open) {
        panel.side = DK_PANEL_SIDE_RIGHT;
        panel.open = 1;
        panel.items = p->menu.item;
        panel.count = p->menu.count;
        panel.selected = panel_cursor_at(&p->menu.cursor);
        screen.menu = &panel;
    }
    const mapping_screen_shown shown = mapping_screen_draw(c, &screen);
    if (shown.list_rows)
        dk_focus_list_shown(&p->focus, p->rows_list, shown.list_rows);
}
