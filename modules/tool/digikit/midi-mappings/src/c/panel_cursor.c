/* panel_cursor: see panel_cursor.h. */
#include "panel_cursor.h"

/* no row is a heading */
static void panel_row(void *arg, uint32_t index, dk_browser_item *out)
{
    (void)arg;
    (void)index;
    (void)out;
}

static dk_browser_view panel_rows(const panel_cursor *p)
{
    dk_browser_view rows = dk_browser_view_make(0, p->count);
    rows.item = panel_row;
    return rows;
}

void panel_cursor_open(panel_cursor *p, dk_ui_view *view, uint32_t count, uint32_t at)
{
    dk_focus_init(&p->focus, view);
    p->list = dk_focus_add_list(&p->focus);
    panel_cursor_rows(p, count, at);
}

void panel_cursor_rows(panel_cursor *p, uint32_t count, uint32_t at)
{
    p->count = count;
    const dk_browser_view rows = panel_rows(p);
    dk_focus_list_select(&p->focus, p->list, &rows, at);
}

panel_answer panel_cursor_key(panel_cursor *p, const dk_input_event *e)
{
    const dk_browser_view rows = panel_rows(p);
    const dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_route route;
    dk_focus_route(&p->focus, e, &sources, &route);
    if (!route.handled)
        return PANEL_TAKEN;
    if (route.action == DK_FOCUS_LIST_PICKED)
        return PANEL_PICKED;
    if (route.action == DK_FOCUS_LIST_BACK)
        return PANEL_BACK;
    if (route.action == DK_FOCUS_LIST_ADJUSTED)
        return route.arg0 < 0 ? PANEL_LEFT : PANEL_RIGHT;
    return PANEL_TAKEN;
}

uint32_t panel_cursor_at(panel_cursor *p)
{
    const dk_browser_view rows = panel_rows(p);
    return dk_focus_list_selected(&p->focus, p->list, &rows);
}

void panel_cursor_shown(panel_cursor *p, uint32_t rows)
{
    dk_focus_list_shown(&p->focus, p->list, rows);
}

uint32_t panel_cursor_top(panel_cursor *p)
{
    return dk_focus_list_top(&p->focus, p->list);
}
