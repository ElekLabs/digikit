/* way_back: see way_back.h. */
#include "way_back.h"

#include "../rules/rules.h"

void way_back_clear(way_back *back)
{
    back->slot = 0;
    back->edit = 0;
    back->let_go = 0;
    knob_list_clear(&back->knobs);
}

uint8_t way_back_on(const way_back *back)
{
    return (back->knobs.count || back->let_go) && !back->edit ? back->slot : 0;
}

uint8_t way_back_edit(const way_back *back)
{
    return back->edit ? back->slot : 0;
}

int way_back_waits(const way_back *back)
{
    return !back->slot && back->knobs.count;
}

int way_back_empty(const way_back *back)
{
    return !back->knobs.count && !back->let_go && !back->edit;
}

/* The place of the first entry whose knob is not there, or -1. */
static int missing(const way_back *back, const snapshots_calls *calls)
{
    for (int i = 0; i < back->knobs.count; i++) {
        int32_t value = 0;
        const knob *k = &back->knobs.knobs[i];
        if (rules_read(calls->get(k->id, k->track, &value)) == RULES_MISSING)
            return i;
    }
    return -1;
}

int way_back_hold(way_back *back, const knob *entry, const snapshots_calls *calls)
{
    if (knob_list_put(&back->knobs, entry, KNOB_LIST_MAX) == 0)
        return 0;
    knob_list_remove(&back->knobs, missing(back, calls));
    return knob_list_put(&back->knobs, entry, KNOB_LIST_MAX);
}

int way_back_append(way_back *back, const knob *entry, const snapshots_calls *calls)
{
    if (knob_list_append(&back->knobs, entry, KNOB_LIST_MAX) == 0)
        return 0;
    return way_back_hold(back, entry, calls);
}

int way_back_forget(way_back *back, dk_param_id id, uint8_t track)
{
    const int at = knob_list_find(&back->knobs, id, track);
    knob_list_remove(&back->knobs, at);
    return at >= 0;
}

void way_back_forget_track(way_back *back, uint8_t track)
{
    knob_list_remove_track(&back->knobs, track);
}

int way_back_let_go(way_back *back, uint32_t tracks)
{
    int changed = 0;
    /* from the end: a removal moves what follows */
    for (int i = back->knobs.count; i-- > 0;)
        if ((tracks >> back->knobs.knobs[i].track) & 1u) {
            knob_list_remove(&back->knobs, i);
            changed = 1;
        }
    if (back->slot == WAY_BACK_MORPH && (uint16_t)(tracks & ~(uint32_t)back->let_go)) {
        back->let_go |= (uint16_t)tracks;
        changed = 1;
    }
    return changed;
}
