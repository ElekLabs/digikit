/* group_filter: see group_filter.h. */
#include "group_filter.h"

#include <dk/core/text.h>

int group_filter_open(group_filter *f, dk_ui_view *view, const mapping_list *list, uint32_t group)
{
    uint32_t groups[MAPPING_GROUPS], at = 0;
    const uint32_t n = mapping_list_groups(list, groups);
    if (n < 2)
        return 0;
    f->count = n + 1;
    for (uint32_t i = 0; i < f->count; i++) {
        f->group[i] = i ? groups[i - 1] : MAPPING_ALL_GROUPS;
        if (i)
            mapping_text_group(f->text[i], f->group[i]);
        else
            dk_text_copy(f->text[i], sizeof f->text[i], "ALL");
        f->item[i] = f->text[i];
        if (f->group[i] == group)
            at = i;
    }
    f->open = 1;
    panel_cursor_open(&f->cursor, view, f->count, at);
    return 1;
}

void group_filter_close(group_filter *f)
{
    f->open = 0;
}

int group_filter_key(group_filter *f, const dk_input_event *e)
{
    const panel_answer answer = panel_cursor_key(&f->cursor, e);
    if (answer == PANEL_PICKED || answer == PANEL_RIGHT || answer == PANEL_BACK ||
        answer == PANEL_LEFT)
        f->open = 0;
    return answer == PANEL_PICKED || answer == PANEL_RIGHT;
}

uint32_t group_filter_group(group_filter *f)
{
    return f->group[panel_cursor_at(&f->cursor)];
}
