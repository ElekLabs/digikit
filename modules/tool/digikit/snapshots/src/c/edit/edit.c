/* edit: see edit.h. */
#include "edit.h"

#include <dk/core/status.h>

#include "../snapshot/work.h"

void edit_drop(edit *e, const snapshots_calls *calls)
{
    knob_values_free(&e->own, calls);
    e->slot = 0;
}

/* The values that were read are the live ones; the kit's own are those from before what is on, and from before what the plan puts back. What the last look saw
   is what the plan writes. */
static void own_from(knob_values *own, const recall *plan)
{
    for (int i = 0; i < plan->next.knobs.count; i++) {
        const knob *k = &plan->next.knobs.knobs[i];
        knob_value *value = knob_values_find(own, k->track, k->id);
        if (value)
            value->value = k->before;
    }
    for (int i = 0; i < plan->count; i++) {
        const recall_write *w = &plan->writes[i];
        knob_value *value = knob_values_find(own, w->entry.track, w->entry.id);
        if (!value)
            continue;
        value->seen = w->value;
        if (w->puts_back)
            value->value = w->value;
    }
}

int32_t edit_begin(edit *e, const snapshots_calls *calls, uint8_t slot)
{
    const int32_t step = calls->turn_goes_to_step();
    if (step == TURN_RECORDED || step < 0)
        return step < 0 ? step : DK_E_STATE;
    const int32_t pattern = calls->pattern();
    if (pattern < 0)
        return pattern;
    const uint32_t kit = calls->kit();
    if (!kit)
        return DK_E_BUSY;
    int32_t r = snapshot_store_way_back(calls, kit, &work.now);
    if (r == 0)
        r = snapshot_store_load(calls, slot, &e->taken);
    if (r == 0)
        r = knob_values_read(&e->own, calls, ALL_TRACKS);
    if (r == 0) {
        recall_on(&work.now, slot, &e->taken, calls, &work.plan);
        work.plan.next.edit = 1;
        own_from(&e->own, &work.plan);
        r = snapshots_carry_out(calls, kit, &work.plan);
    }
    if (r != 0) {
        knob_values_free(&e->own, calls);
        return r;
    }
    e->back = work.plan.next;
    e->kit = kit;
    e->pattern = (uint8_t)pattern;
    e->next_track = 0;
    e->relist = 0;
    e->slot = slot;
    return 0;
}

/* One knob of `track` that was turned: it joins the snapshot and the way back, or goes back. */
static edit_seen turned(edit *e, const snapshots_calls *calls, uint8_t track,
                        const knob_change *change)
{
    const dk_param_id id = change->was->id;
    const knob taken = {id, track, change->value, 0};
    const knob back = {id, track, change->value, change->was->value};
    const int room = e->taken.count < KNOB_LIST_MAX || knob_list_find(&e->taken, id, track) >= 0;
    work.now = e->back;
    if (!room || way_back_hold(&e->back, &back, calls) != 0) {
        calls->set(id, track, change->was->seen);
        return EDIT_SEEN_MAX;
    }
    if (snapshot_store_keep_way_back(calls, e->kit, &e->back) != 0) {
        e->back = work.now;
        calls->set(id, track, change->was->seen);
        return EDIT_SEEN_NO_ROOM;
    }
    knob_list_put(&e->taken, &taken);
    change->was->seen = change->value;
    return EDIT_SEEN_TURN;
}

/* A change that is not the snapshot's: the value is the knob's own from now, so its way back ends. The snapshot keeps what it had for the knob. */
static void absorb(edit *e, const snapshots_calls *calls, uint8_t track, const knob_change *change)
{
    work.now = e->back;
    if (way_back_forget(&e->back, change->was->id, track) &&
        snapshot_store_keep_way_back(calls, e->kit, &e->back) != 0) {
        e->back = work.now;
        return;
    }
    change->was->value = change->was->seen = change->value;
}

/* Reads a track anew that is due; while that fails it stays due. */
static void reread(edit *e, const snapshots_calls *calls, uint8_t track)
{
    if (((e->relist >> track) & 1u) && knob_values_read_track(&e->own, calls, track) == 0)
        e->relist &= (uint16_t)~(1u << track);
}

/* New content of `track` (E): its knobs leave the snapshot and the way back, and the new values are the start. 0 when the project takes no write now: the
   next look tries again. */
static int new_content(edit *e, const snapshots_calls *calls, uint8_t track)
{
    work.now = e->back;
    way_back_forget_track(&e->back, track);
    if (snapshot_store_keep_way_back(calls, e->kit, &e->back) != 0) {
        e->back = work.now;
        return 0;
    }
    knob_list_remove_track(&e->taken, track);
    knob_values_drop_track(&e->own, calls, track);
    e->relist |= (uint16_t)(1u << track);
    reread(e, calls, track);
    return 1;
}

/* `step`: what a turn does now. */
static edit_seen compare_track(edit *e, const snapshots_calls *calls, uint8_t track, int32_t step)
{
    knob_change changes[RULES_MANY];
    edit_seen seen = EDIT_SEEN_NOTHING;
    int left = 0;
    reread(e, calls, track);
    const int n = knob_values_changed(&e->own, calls, track, changes, &left);
    if (rules_new_content(n))
        return new_content(e, calls, track) ? EDIT_SEEN_NEW : EDIT_SEEN_NO_ROOM;
    for (int i = 0; i < n; i++) {
        if (step) {
            absorb(e, calls, track, &changes[i]);
            continue;
        }
        const edit_seen one = turned(e, calls, track, &changes[i]);
        if (one > seen)
            seen = one;
    }
    /* another machine: the knobs that came with it are watched from now */
    if (left) {
        e->relist |= (uint16_t)(1u << track);
        reread(e, calls, track);
    }
    return seen;
}

/* Whether the project still holds the way back of this EDIT: another project does not. 1, 0, or -1 while that is not known. */
static int still_there(const edit *e, const snapshots_calls *calls)
{
    if (snapshot_store_way_back(calls, e->kit, &work.now) != 0)
        return -1;
    const uint32_t stored = snapshot_store_stamp(&work.now);
    return way_back_edit(&work.now) == e->slot && stored == snapshot_store_stamp(&e->back);
}

edit_seen edit_watch(edit *e, const snapshots_calls *calls)
{
    /* first of all: a project that went takes its EDIT with it, also from another pattern */
    const int there = still_there(e, calls);
    if (there == 0) {
        edit_drop(e, calls);
        return EDIT_SEEN_GONE;
    }
    const uint32_t kit = calls->kit();
    if (there < 0 || !kit)
        return EDIT_SEEN_NOTHING;
    if (kit != e->kit)
        return EDIT_SEEN_AWAY;
    const int32_t step = calls->turn_goes_to_step();
    if (step < 0)
        return EDIT_SEEN_NOTHING;
    /* the next track that has knobs, so that each is seen again soon */
    uint8_t next = e->next_track;
    for (int i = 0; i < VALUE_TRACKS && !e->own.count[next]; i++)
        next = (uint8_t)((next + 1u) % VALUE_TRACKS);
    e->next_track = (uint8_t)((next + 1u) % VALUE_TRACKS);
    edit_seen seen = compare_track(e, calls, next, step);
    const int32_t selected = calls->selected_track();
    if (selected >= 0 && selected < VALUE_TRACKS && selected != next) {
        const edit_seen one = compare_track(e, calls, (uint8_t)selected, step);
        if (one > seen)
            seen = one;
    }
    return step == TURN_RECORDED ? EDIT_SEEN_RECORDING : seen;
}

/* The turns that no pass has seen yet, then whether EDIT may write now. */
static int32_t catch_up(edit *e, const snapshots_calls *calls)
{
    if (calls->kit() != e->kit)
        return DK_E_STATE;
    const int there = still_there(e, calls);
    const int32_t step = calls->turn_goes_to_step();
    if (there != 1 || step < 0)
        return DK_E_BUSY;
    for (uint8_t track = 0; track < VALUE_TRACKS; track++)
        if (compare_track(e, calls, track, step) == EDIT_SEEN_NO_ROOM)
            return DK_E_SET_FULL;
    return 0;
}

/* The kit's own values come back and nothing is on. */
static int32_t end(edit *e, const snapshots_calls *calls)
{
    recall_off(&e->back, calls, &work.plan);
    const int32_t r = snapshots_carry_out(calls, e->kit, &work.plan);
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
    return r == 0 || r == DK_E_SET_FULL ? end(e, calls) : r;
}
