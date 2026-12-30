/* mapping_list: see mapping_list.h. */
#include "mapping_list.h"

static uint32_t key_of(const dk_midi_row *row)
{
    return mapping_group(row) << 8 | row->slot;
}

/* the rows come in slot order: an insertion sort by group is short and keeps that order */
static void sort(mapping_list *l)
{
    for (uint32_t i = 1; i < l->count; i++) {
        const dk_midi_row row = l->row[i];
        uint32_t at = i;
        for (; at && key_of(&l->row[at - 1]) > key_of(&row); at--)
            l->row[at] = l->row[at - 1];
        l->row[at] = row;
    }
}

static void read(mapping_list *l)
{
    const int32_t n = l->source->list(0, l->row, MAPPING_SLOTS);
    /* after the call: the first read of the service gives the revision its first value */
    l->revision = l->source->revision();
    l->failed = mapping_refusal_of(n);
    if (n < 0)
        return;
    l->count = (uint32_t)n;
    sort(l);
}

int mapping_list_poll(mapping_list *l)
{
    if (l->source->revision() == l->revision)
        return 0;
    read(l);
    return 1;
}

void mapping_list_open(mapping_list *l, const mapping_source *source)
{
    l->source = source;
    l->count = 0;
    read(l);
}

const dk_midi_row *mapping_list_find(const mapping_list *l, const mapping_ref *ref)
{
    for (uint32_t i = 0; i < l->count; i++)
        if (mapping_ref_is(ref, &l->row[i]))
            return &l->row[i];
    return 0;
}

uint32_t mapping_list_groups(const mapping_list *l, uint32_t *out)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < l->count; i++)
        if (!n || out[n - 1] != mapping_group(&l->row[i]))
            out[n++] = mapping_group(&l->row[i]);
    return n;
}
