/* mapping_rows: see mapping_rows.h. */
#include "mapping_rows.h"

/* What one row is: the mapping, or the group of a heading. */
typedef struct place {
    const dk_midi_row *mapping;
    uint32_t group;
    uint32_t position; /* of the mapping among the mappings of the rows */
} place;

/* Walks the rows to `row`; `*rows` receives the number of rows. 0 when there is no such row. */
static int find_row(const mapping_rows *r, uint32_t row, place *out, uint32_t *rows)
{
    uint32_t at = 0, position = 0, last = 0;
    int found = 0;
    for (uint32_t i = 0; i < r->list->count; i++) {
        const dk_midi_row *mapping = &r->list->row[i];
        const uint32_t group = mapping_group(mapping);
        if (r->only != MAPPING_ALL_GROUPS && group != r->only)
            continue;
        if (position && group != last) {
            if (at++ == row) {
                out->mapping = 0;
                out->group = group;
                out->position = position;
                found = 1;
            }
        }
        if (at++ == row) {
            out->mapping = mapping;
            out->group = group;
            out->position = position;
            found = 1;
        }
        position++;
        last = group;
    }
    *rows = at;
    return found;
}

void mapping_rows_of(mapping_rows *r, const mapping_list *list, uint32_t only)
{
    r->list = list;
    r->only = only;
}

uint32_t mapping_rows_count(const mapping_rows *r)
{
    place at;
    uint32_t rows;
    find_row(r, 0, &at, &rows);
    return rows;
}

const dk_midi_row *mapping_rows_at(const mapping_rows *r, uint32_t row)
{
    place at;
    uint32_t rows;
    return find_row(r, row, &at, &rows) ? at.mapping : 0;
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
    place at;
    uint32_t rows;
    if (!find_row(r, index, &at, &rows))
        return;
    if (!at.mapping) {
        mapping_text_group(r->heading, at.group, r->list->actions);
        out->name = r->heading;
        out->header = 1;
        return;
    }
    mapping_info_read(at.mapping, r->list->actions, &r->info);
    out->name = r->info.name;
    out->state = mapping_text_state(r->info.state);
    if (at.mapping->state == DK_MIDI_UNKNOWN)
        return;
    mapping_text_source(r->source, &at.mapping->mapping);
    mapping_text_channel(r->channel, &at.mapping->mapping);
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
    place at = {0, 0, 0};
    uint32_t rows, mappings = 0;
    const int found = find_row(r, cursor, &at, &rows);
    for (uint32_t i = 0; i < r->list->count; i++)
        mappings +=
            r->only == MAPPING_ALL_GROUPS || mapping_group(&r->list->row[i]) == r->only ? 1u : 0u;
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
