/* edit: see edit.h. */
#include "edit.h"

#include <dk/core/status.h>

void edit_drop(edit *e, const snapshots_calls *calls)
{
    own_values_free(&e->own, calls);
    e->slot = 0;
}

/* Sets the snapshot over the kit's own values, with a way back that is EDIT's. */
static int32_t set_snapshot(edit *e, const snapshots_calls *calls, uint8_t slot)
{
    static way_back none;
    static recall plan;
    way_back_clear(&none);
    recall_press(&none, slot, &e->taken, calls, &plan);
    plan.next.slot = slot;
    plan.next.edit = 1;
    const int32_t r = snapshots_carry_out(calls, e->kit, &plan);
    e->back = plan.next;
    return r;
}

int32_t edit_begin(edit *e, const snapshots_calls *calls, uint8_t slot)
{
    const int32_t recording = calls->live_recording();
    if (recording)
        return recording < 0 ? recording : DK_E_STATE;
    const int32_t pattern = calls->pattern();
    if (pattern < 0)
        return pattern;
    const uint32_t kit = calls->kit();
    if (!kit)
        return DK_E_BUSY;
    const uint8_t was_on = snapshots_on(calls);
    int32_t r = snapshots_off(calls);
    if (r != 0)
        return r;
    r = own_values_read(&e->own, calls);
    if (r == 0) {
        int broken = 0;
        snapshot_store_load(calls, slot, &e->taken, &broken);
        e->kit = kit;
        e->pattern = (uint8_t)pattern;
        e->next_track = 0;
        r = set_snapshot(e, calls, slot);
    }
    if (r != 0) {
        own_values_free(&e->own, calls);
        if (was_on)
            snapshots_press(calls, was_on);
        return r;
    }
    e->slot = slot;
    return 0;
}

/* One knob of `track` that has another value than EDIT last saw. */
static edit_seen turned(edit *e, const snapshots_calls *calls, uint8_t track, const own_value *own,
                        int16_t current, int16_t expected)
{
    static way_back kept;
    const knob taken = {own->id, track, current, 0};
    const int room =
        e->taken.count < KNOB_LIST_MAX || knob_list_find(&e->taken, own->id, track) >= 0;
    knob back = {own->id, track, current, own->value};
    kept = e->back;
    if (!room || knob_list_put(&e->back.knobs, &back) != 0) {
        calls->set(own->id, track, expected);
        return EDIT_SEEN_MAX;
    }
    if (snapshot_store_keep_way_back(calls, e->kit, &e->back) != 0) {
        e->back = kept;
        calls->set(own->id, track, expected);
        return EDIT_SEEN_NO_ROOM;
    }
    knob_list_put(&e->taken, &taken);
    return EDIT_SEEN_TURN;
}

/* The worst of two: a refusal is said over a turn. */
static edit_seen worse(edit_seen a, edit_seen b)
{
    return a > b ? a : b;
}

static edit_seen compare_track(edit *e, const snapshots_calls *calls, uint8_t track)
{
    edit_seen seen = EDIT_SEEN_NOTHING;
    for (uint32_t i = e->own.first[track]; i < e->own.first[track + 1u]; i++) {
        const own_value *own = &e->own.entries[i];
        int32_t value = 0;
        if (calls->get(own->id, track, &value) != 0)
            continue;
        const int at = knob_list_find(&e->taken, own->id, track);
        const int16_t expected = at >= 0 ? e->taken.knobs[at].target : own->value;
        if ((int16_t)value != expected)
            seen = worse(seen, turned(e, calls, track, own, (int16_t)value, expected));
    }
    return seen;
}

/* Whether the project still holds the way back of this EDIT: a project that was loaded does not. */
static int still_there(const edit *e, const snapshots_calls *calls)
{
    static way_back stored;
    snapshot_store_way_back(calls, e->kit, &stored);
    return stored.edit && stored.slot == e->slot;
}

edit_seen edit_watch(edit *e, const snapshots_calls *calls)
{
    const uint32_t kit = calls->kit();
    if (!kit)
        return EDIT_SEEN_NOTHING;
    if (kit != e->kit)
        return EDIT_SEEN_AWAY;
    if (!still_there(e, calls)) {
        edit_drop(e, calls);
        return EDIT_SEEN_GONE;
    }
    const uint8_t next = e->next_track;
    e->next_track = (uint8_t)((next + 1u) % OWN_TRACKS);
    edit_seen seen = compare_track(e, calls, next);
    const int32_t selected = calls->selected_track();
    if (selected >= 0 && selected < OWN_TRACKS && selected != next)
        seen = worse(seen, compare_track(e, calls, (uint8_t)selected));
    return seen;
}

/* The turns that no pass has seen yet, then whether EDIT may write now. */
static int32_t catch_up(edit *e, const snapshots_calls *calls)
{
    if (calls->kit() != e->kit)
        return DK_E_STATE;
    for (uint8_t track = 0; track < OWN_TRACKS; track++)
        if (compare_track(e, calls, track) == EDIT_SEEN_NO_ROOM)
            return DK_E_SET_FULL;
    return 0;
}

/* The kit's own values come back and nothing is on. */
static int32_t end(edit *e, const snapshots_calls *calls)
{
    static recall plan;
    recall_off(&e->back, calls, &plan);
    const int32_t r = snapshots_carry_out(calls, e->kit, &plan);
    if (r == 0)
        edit_drop(e, calls);
    return r;
}

int32_t edit_save(edit *e, const snapshots_calls *calls)
{
    int32_t r = catch_up(e, calls);
    if (r == 0 && e->taken.count)
        r = snapshot_store_keep(calls, e->slot, &e->taken);
    return r == 0 ? end(e, calls) : r;
}

int32_t edit_cancel(edit *e, const snapshots_calls *calls)
{
    /* a full project does not stop a cancel: the knob that was turned last has gone back */
    const int32_t r = catch_up(e, calls);
    return r == DK_E_STATE ? r : end(e, calls);
}
