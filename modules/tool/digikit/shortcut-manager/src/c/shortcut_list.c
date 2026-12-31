/* shortcut_list: see shortcut_list.h. */
#include "shortcut_list.h"

#include <dk/ui/components/column_row.h>

#include "key_text.h"

static int starts_module(const shortcut_list *l, uint32_t i)
{
    return i == 0 || l->entry[i].module != l->entry[i - 1].module;
}

uint32_t shortcut_list_modules(const shortcut_list *l)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < l->count; i++)
        n += (uint32_t)starts_module(l, i);
    return n;
}

uint32_t shortcut_list_span(const shortcut_list *l, uint32_t k, uint32_t *first)
{
    uint32_t i = 0;
    for (; i < l->count; i++)
        if (starts_module(l, i) && k-- == 0)
            break;
    if (i == l->count)
        return 0;
    uint32_t end = i + 1;
    while (end < l->count && !starts_module(l, end))
        end++;
    *first = i;
    return end - i;
}

int32_t shortcut_list_module(const shortcut_list *l, uint32_t module)
{
    int32_t k = -1;
    for (uint32_t i = 0; i < l->count; i++) {
        k += starts_module(l, i);
        if (l->entry[i].module == module)
            return k;
    }
    return -1;
}

int32_t shortcut_list_find(const shortcut_list *l, uint32_t module, uint32_t action)
{
    for (uint32_t i = 0; i < l->count; i++)
        if (l->entry[i].module == module && l->entry[i].action == action)
            return (int32_t)i;
    return -1;
}

/* The mark the user must see first: a clash, then a stock combination, then an action of one page, then keys that the user chose. */
static char mark_of(uint32_t marks)
{
    if (marks & (DK_SHORTCUT_CLASH | DK_SHORTCUT_NO_ROOM))
        return DK_COLUMN_MARK_CLASH;
    if (marks & DK_SHORTCUT_STOCK)
        return DK_COLUMN_MARK_STOCK;
    if (marks & DK_SHORTCUT_PAGE_ONLY)
        return DK_COLUMN_MARK_PAGE;
    if (marks & DK_SHORTCUT_CHANGED)
        return DK_COLUMN_MARK_CHANGED;
    return DK_COLUMN_MARK_NONE;
}

void shortcut_list_module_row(const shortcut_list *l, uint32_t k, shortcuts_screen_row *out)
{
    uint32_t first = 0, marks = 0;
    const uint32_t actions = shortcut_list_span(l, k, &first);
    for (uint32_t i = 0; i < actions; i++)
        marks |= l->entry[first + i].marks;
    dk_line_text name = dk_line_text_make(out->name, sizeof out->name);
    dk_line_text keys = dk_line_text_make(out->keys, sizeof out->keys);
    out->mark = mark_of(marks & (DK_SHORTCUT_CLASH | DK_SHORTCUT_NO_ROOM));
    if (!actions)
        return;
    dk_line_text_add(&name, l->entry[first].module_name);
    dk_line_text_number(&keys, actions);
}

void shortcut_list_action_row(const shortcut_list *l, uint32_t index, shortcuts_screen_row *out)
{
    dk_line_text name = dk_line_text_make(out->name, sizeof out->name);
    dk_line_text keys = dk_line_text_make(out->keys, sizeof out->keys);
    out->mark = DK_COLUMN_MARK_NONE;
    if (index >= l->count)
        return;
    const dk_shortcut_entry *e = &l->entry[index];
    dk_line_text_add(&name, e->label);
    key_text_add(&keys, l->device, e->hold, e->press, e->press_count);
    out->mark = mark_of(e->marks);
}
