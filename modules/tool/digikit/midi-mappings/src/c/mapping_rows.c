/* mapping_rows: see mapping_rows.h. */
#include "mapping_rows.h"

#include "grouped_rows.h"

/* the mappings that the rows show: all, or those of the kept group */
static int mapping_shown(const void *arg, uint32_t index, uint32_t *group)
{
    const mapping_rows *r = arg;
    *group = mapping_group(&r->list->row[index]);
    return r->only == MAPPING_ALL_GROUPS || *group == r->only;
}

static int find_row(const mapping_rows *r, uint32_t row, grouped_row *out, uint32_t *rows)
{
    return grouped_rows_at(r->list->count, mapping_shown, r, row, out, rows);
}

static const dk_midi_row *mapping_of(const mapping_rows *r, const grouped_row *at)
{
    return at->item < 0 ? 0 : &r->list->row[at->item];
}

void mapping_rows_of(mapping_rows *r, const mapping_list *list, uint32_t only)
{
    r->list = list;
    r->only = only;
}

uint32_t mapping_rows_count(const mapping_rows *r)
{
    grouped_row at;
    uint32_t rows;
    find_row(r, 0, &at, &rows);
    return rows;
}

const dk_midi_row *mapping_rows_at(const mapping_rows *r, uint32_t row)
{
    grouped_row at;
    uint32_t rows;
    return find_row(r, row, &at, &rows) ? mapping_of(r, &at) : 0;
}

int32_t mapping_rows_of_slot(const mapping_rows *r, uint32_t slot)
{
    const uint32_t count = mapping_rows_count(r);
    for (uint32_t row = 0; row < count; row++) {
        const dk_midi_row *mapping = mapping_rows_at(r, row);
        if (mapping && mapping->slot == slot)
            return (int32_t)row;
    }
    return -1;
}

static void mapping_item(void *arg, uint32_t index, dk_detail_list_item *out)
{
    mapping_rows *r = arg;
    grouped_row at;
    uint32_t rows;
    if (!find_row(r, index, &at, &rows))
        return;
    const dk_midi_row *mapping = mapping_of(r, &at);
    if (!mapping) {
        mapping_text_group(r->heading, at.group, r->list->actions);
        out->name = r->heading;
        out->header = 1;
        return;
    }
    mapping_info_read(mapping, r->list->actions, &r->info);
    out->name = r->info.name;
    out->state = mapping_text_state(r->info.state);
    if (mapping->state == DK_MIDI_UNKNOWN)
        return;
    mapping_text_source(r->source, &mapping->mapping);
    mapping_text_channel(r->channel, &mapping->mapping);
    out->value = r->source;
    out->right = r->channel;
}

static void mapping_heading(void *arg, uint32_t index, dk_browser_item *out)
{
    const mapping_rows *r = arg;
    out->header = index < mapping_rows_count(r) && !mapping_rows_at(r, index);
}

dk_browser_view mapping_rows_browser(mapping_rows *r)
{
    dk_browser_view view = dk_browser_view_make(0, mapping_rows_count(r));
    view.arg = r;
    view.item = mapping_heading;
    return view;
}

dk_detail_list_view mapping_rows_view(mapping_rows *r, uint32_t cursor)
{
    dk_detail_list_view view = {0};
    grouped_row at = {-1, 0, 0};
    uint32_t rows, mappings = 0, group;
    const int found = find_row(r, cursor, &at, &rows);
    for (uint32_t i = 0; i < r->list->count; i++)
        mappings += mapping_shown(r, i, &group) ? 1u : 0u;
    view.count = rows;
    view.cursor = cursor;
    view.item_count = mappings;
    view.item_position = at.position;
    view.arg = r;
    view.item = mapping_item;
    if (found) {
        mapping_text_group(r->group, at.group, r->list->actions);
        view.group = r->group;
    }
    view.narrowed = r->only != MAPPING_ALL_GROUPS;
    return view;
}
