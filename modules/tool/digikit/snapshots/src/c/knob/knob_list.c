/* knob_list: see knob_list.h. */
#include "knob_list.h"

void knob_list_clear(knob_list *list)
{
    list->count = 0;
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

int knob_list_put(knob_list *list, const knob *one)
{
    int at = knob_list_find(list, one->id, one->track);
    if (at >= 0) {
        list->knobs[at] = *one;
        return 0;
    }
    if (list->count >= KNOB_LIST_MAX)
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
