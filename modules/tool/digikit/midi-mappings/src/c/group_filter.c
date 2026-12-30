/* group_filter: see group_filter.h. */
#include "group_filter.h"

#include <dk/core/text.h>

#define ALL_ENTRY 0xffu

/* The entries of `list`; returns the entry of `group`, or 0 (ALL). */
static uint32_t entries(group_filter *f, const mapping_list *list, uint32_t group)
{
    uint32_t groups[MAPPING_GROUPS], at = 0;
    const uint32_t n = mapping_list_groups(list, groups);
    f->count = n + 1;
    f->group[0] = ALL_ENTRY;
    for (uint32_t i = 0; i < n; i++) {
        f->group[i + 1] = (uint8_t)groups[i];
        if (groups[i] == group)
            at = i + 1;
    }
    return at;
}

void group_filter_open(group_filter *f, dk_ui_view *view, const mapping_list *list, uint32_t group)
{
    const uint32_t at = entries(f, list, group);
    /* one group has nothing to narrow */
    if (f->count < 3)
        return;
    f->open = 1;
    panel_cursor_open(&f->cursor, view, f->count, at);
}

void group_filter_close(group_filter *f)
{
    f->open = 0;
}

void group_filter_follow(group_filter *f, const mapping_list *list)
{
    if (!f->open)
        return;
    const uint32_t at = entries(f, list, group_filter_group(f));
    if (f->count < 3)
        f->open = 0;
    else
        panel_cursor_rows(&f->cursor, f->count, at);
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
    const uint32_t group = f->group[panel_cursor_at(&f->cursor)];
    return group == ALL_ENTRY ? MAPPING_ALL_GROUPS : group;
}

void group_filter_text(const group_filter *f, uint32_t index, char out[MAPPING_TEXT_BYTES])
{
    if (f->group[index] == ALL_ENTRY)
        dk_text_copy(out, MAPPING_TEXT_BYTES, "ALL");
    else
        mapping_text_group(out, f->group[index]);
}
