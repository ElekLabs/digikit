/* page_lists: see page_lists.h. */
#include "page_lists.h"

#include <dk/shared/keys.h>

/* a chain of compares on the action of a list would become a PC-relative jump table, which is not ColdFire code the packer accepts */
#pragma GCC optimize("no-jump-tables")

/* no row is a header */
static void plain_row(void *arg, uint32_t index, dk_browser_item *out)
{
    (void)arg;
    (void)index;
    (void)out;
}

dk_browser_view page_lists_rows(const shortcut_page *p, uint32_t view)
{
    dk_browser_view rows = dk_browser_view_make(0, shortcut_page_count(p, view));
    rows.item = plain_row;
    return rows;
}

/* A list on its first row. */
static void list_new(page_lists *l, uint32_t view)
{
    dk_focus_init(&l->focus[view], l->view);
    l->list[view] = dk_focus_add_list(&l->focus[view]);
}

static uint32_t selected(page_lists *l, const shortcut_page *p, uint32_t view)
{
    const dk_browser_view rows = page_lists_rows(p, view);
    return dk_focus_list_selected(&l->focus[view], l->list[view], &rows);
}

uint32_t page_lists_row(page_lists *l, const shortcut_page *p)
{
    return selected(l, p, shortcut_page_view(p));
}

/* The list `view` on the module or action of the page's cursor, or on the nearest row when that is gone; the page then knows where the cursor is. */
static void restore(page_lists *l, shortcut_page *p, uint32_t view)
{
    const int32_t row = shortcut_page_row_of_cursor(p, view);
    if (row >= 0) {
        const dk_browser_view rows = page_lists_rows(p, view);
        dk_focus_list_select(&l->focus[view], l->list[view], &rows, (uint32_t)row);
    }
    shortcut_page_moved(p, view, selected(l, p, view));
}

void page_lists_follow(page_lists *l, shortcut_page *p)
{
    const uint32_t shows = shortcut_page_view(p);
    /* a module opens on its first action, and each question starts on its first place */
    if (shows == SHORTCUT_ACTIONS && l->shows == SHORTCUT_MODULES)
        list_new(l, SHORTCUT_ACTIONS);
    if (shows == SHORTCUT_SCOPES && l->shows != SHORTCUT_SCOPES)
        list_new(l, SHORTCUT_SCOPES);
    l->shows = shows;
    restore(l, p, SHORTCUT_MODULES);
    if (p->level == SHORTCUT_ACTIONS)
        restore(l, p, SHORTCUT_ACTIONS);
}

void page_lists_open(page_lists *l, dk_ui_view *view, const shortcut_page *p)
{
    l->view = view;
    l->shows = shortcut_page_view(p);
    for (uint32_t i = 0; i < SHORTCUT_LISTS; i++)
        list_new(l, i);
}

int page_lists_key(page_lists *l, shortcut_page *p, const dk_input_event *e)
{
    const uint32_t view = shortcut_page_view(p);
    const uint32_t row = selected(l, p, view);
    int what = shortcut_page_key(p, e, row);
    if (what == SHORTCUT_PASS)
        return what;
    if (what == SHORTCUT_ROUTE) {
        const dk_browser_view rows = page_lists_rows(p, view);
        const dk_focus_sources sources = dk_focus_sources_make(0, &rows);
        dk_route route;
        dk_focus_route(&l->focus[view], e, &sources, &route);
        if (!route.handled)
            /* the question where to save takes every key */
            return view == SHORTCUT_SCOPES ? SHORTCUT_TAKEN : SHORTCUT_PASS;
        what = SHORTCUT_TAKEN;
        if (route.action == DK_FOCUS_LIST_MOVED)
            shortcut_page_moved(p, view, selected(l, p, view));
        else if (route.action == DK_FOCUS_LIST_PICKED)
            shortcut_page_picked(p, (uint32_t)route.arg0);
        else if (route.action == DK_FOCUS_LIST_BACK)
            what = shortcut_page_back(p);
        else if (route.action == DK_FOCUS_LIST_ADJUSTED)
            shortcut_page_adjusted(p, selected(l, p, view), route.arg0,
                                   (e->flags & DK_INPUT_FLAG_FUNC) != 0);
        else
            return what;
        if (route.action == DK_FOCUS_LIST_MOVED || what == SHORTCUT_CLOSE)
            return what;
    }
    page_lists_follow(l, p);
    return what;
}
