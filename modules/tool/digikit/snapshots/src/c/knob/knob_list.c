/* knob_list: see knob_list.h. */
#include "knob_list.h"

void knob_list_clear(knob_list *list)
{
    list->count = 0;
}

int knob_order(const knob *a, const knob *b)
{
    if (a->track != b->track)
        return a->track < b->track ? -1 : 1;
    if (a->id.module != b->id.module)
        return a->id.module < b->id.module ? -1 : 1;
    if (a->id.item != b->id.item)
        return a->id.item < b->id.item ? -1 : 1;
    return 0;
}

void knob_list_sort(knob_list *list)
{
    /* by insertion: one pass over a list that is in order already */
    for (int i = 1; i < list->count; i++) {
        const knob one = list->knobs[i];
        int at = i;
        for (; at > 0 && knob_order(&one, &list->knobs[at - 1]) < 0; at--)
            list->knobs[at] = list->knobs[at - 1];
        list->knobs[at] = one;
    }
}

int knob_list_append(knob_list *list, const knob *one, int max)
{
    if (list->count >= max)
        return -1;
    list->knobs[list->count++] = *one;
    return 0;
}

static int same_knobs_group(const knob *a, const knob *b)
{
    return a->track == b->track && a->id.module == b->id.module;
}

int knob_list_find(const knob_list *list, dk_param_id id, uint8_t track)
{
    for (int i = 0; i < list->count; i++) {
        const knob *k = &list->knobs[i];
        /* the item first: it differs in most knobs */
        if (k->id.item == id.item && k->track == track && k->id.module == id.module)
            return i;
    }
    return -1;
}

int knob_list_put(knob_list *list, const knob *one, int max)
{
    int at = knob_list_find(list, one->id, one->track);
    if (at >= 0) {
        list->knobs[at] = *one;
        return 0;
    }
    if (list->count >= max)
        return -1;
    at = list->count;
    for (int i = list->count; i > 0; i--) {
        if (same_knobs_group(&list->knobs[i - 1], one)) {
            at = i;
            break;
        }
    }
    for (int i = list->count; i > at; i--)
        list->knobs[i] = list->knobs[i - 1];
    list->knobs[at] = *one;
    list->count++;
    return 0;
}

void knob_list_remove(knob_list *list, int at)
{
    if (at < 0 || at >= list->count)
        return;
    for (int i = at; i + 1 < list->count; i++)
        list->knobs[i] = list->knobs[i + 1];
    list->count--;
}

void knob_list_remove_track(knob_list *list, uint8_t track)
{
    for (int i = list->count - 1; i >= 0; i--)
        if (list->knobs[i].track == track)
            knob_list_remove(list, i);
}
