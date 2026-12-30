/* mapping_list: see mapping_list.h. */
#include "mapping_list.h"

/* whether `a` comes after `b` */
static int after(const dk_midi_row *a, const dk_midi_row *b)
{
    const uint32_t ga = mapping_group(a), gb = mapping_group(b);
    return ga > gb || (ga == gb && a->slot > b->slot);
}

/* the rows come in slot order: an insertion sort by group is short and keeps that order */
static void sort(mapping_list *l)
{
    for (uint32_t i = 1; i < l->count; i++) {
        const dk_midi_row row = l->row[i];
        uint32_t at = i;
        for (; at && after(&l->row[at - 1], &row); at--)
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
    const int names = action_list_poll(l->actions);
    if (l->source->revision() == l->revision && !names)
        return 0;
    read(l);
    return 1;
}

void mapping_list_open(mapping_list *l, const mapping_source *source, action_list *actions)
{
    l->source = source;
    l->actions = actions;
    l->count = 0;
    read(l);
}

static int same_record(const dk_midi_mapping *a, const dk_midi_mapping *b)
{
    return a->number == b->number && a->source == b->source && a->target == b->target &&
           a->from == b->from && a->to == b->to && a->code == b->code &&
           a->param.module == b->param.module && a->param.item == b->param.item;
}

int mapping_list_has(const mapping_list *l, const dk_midi_row *seen)
{
    for (uint32_t i = 0; i < l->count; i++)
        if (l->row[i].slot == seen->slot)
            return same_record(&l->row[i].mapping, &seen->mapping);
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
