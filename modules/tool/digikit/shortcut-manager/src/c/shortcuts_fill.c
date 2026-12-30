/* shortcuts_fill: see shortcuts_fill.h. */
#include "shortcuts_fill.h"

/* The list learns the rows its box holds, as dk_focus_list_draw tells it, and gives the first one. */
static uint32_t window(void *arg, uint32_t shown)
{
    shortcuts_shown *s = arg;
    const uint32_t view = shortcut_page_view(s->page);
    dk_focus_list_shown(&s->lists->focus[view], s->lists->list[view], shown);
    return dk_focus_list_top(&s->lists->focus[view], s->lists->list[view]);
}

static void row(void *arg, uint32_t index, shortcuts_screen_row *out)
{
    const shortcuts_shown *s = arg;
    shortcut_page_row(s->page, index, out);
}

void shortcuts_fill(shortcuts_shown *out, const shortcut_page *p, page_lists *lists,
                    dk_scroll_text *scroll)
{
    out->page = p;
    out->lists = lists;
    shortcut_page_title(p, out->title);
    shortcut_page_note(p, out->note);
    out->screen.title = out->title;
    out->screen.note = out->note;
    out->screen.count = shortcut_page_count(p, shortcut_page_view(p));
    out->screen.cursor = page_lists_row(lists, p);
    out->screen.scroll = scroll;
    out->screen.arg = out;
    out->screen.window = window;
    out->screen.row = row;
}
