/* mapping_ref: see mapping_ref.h. */
#include "mapping_ref.h"

int mapping_same(const dk_midi_mapping *a, const dk_midi_mapping *b)
{
    return a->number == b->number && a->source == b->source && a->target == b->target &&
           a->from == b->from && a->to == b->to && a->code == b->code &&
           a->param.module == b->param.module && a->param.item == b->param.item;
}

int mapping_ref_is(const mapping_ref *ref, const dk_midi_row *row)
{
    return row->slot == ref->slot && mapping_same(&row->mapping, &ref->mapping);
}
