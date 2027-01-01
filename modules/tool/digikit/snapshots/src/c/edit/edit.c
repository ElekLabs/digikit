/* edit: see edit.h. */
#include "edit.h"

#include <dk/core/status.h>

#include "../snapshot/current_way_back.h"
#include "../snapshot/work.h"

void edit_drop(edit *e, const snapshots_calls *calls)
{
    knob_values_free(&e->own, calls);
    e->slot = 0;
}

/* The values were read before the writes of `plan`. The kit's own are those from before what is on, and what a knob took is seen. */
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
        if (!value || !w->done)
            continue;
        value->seen = w->value;
        if (w->puts_back)
            value->value = w->value;
    }
}

/* The mark of the sound of `track`, 0 for a track with none to name. A status when it is not known. */
static int32_t sound_of(const snapshots_calls *calls, uint8_t track, uint32_t *mark)
{
    *mark = 0;
    const int32_t r = calls->sound_mark(track, mark);
    return r == DK_E_RANGE ? 0 : r;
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
    int32_t r = current_way_back_read(calls, kit, &work.now);
    if (r == 0)
        r = snapshot_store_load(calls, slot, &e->taken);
    if (r == 0)
        r = knob_values_read(&e->own, calls);
    for (uint8_t track = 0; r == 0 && track < VALUE_TRACKS; track++)
        r = sound_of(calls, track, &e->sound[track]);
    if (r == 0) {
        recall_on(&work.now, slot, &e->taken, calls, &work.plan);
        work.plan.next.edit = 1;
        r = snapshots_carry_out(calls, kit, &work.plan);
    }
    if (r == 0)
        own_from(&e->own, &work.plan);
    else {
        knob_values_free(&e->own, calls);
        return r;
    }
    e->back = work.plan.next;
    e->replaced = 0;
    e->kit = kit;
    e->pattern = (uint8_t)pattern;
    e->next_track = 0;
    e->slot = slot;
    return 0;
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

/* One knob of `track` that was turned: it joins the snapshot and the way back, or stays the hand's. */
static edit_seen turned(edit *e, const snapshots_calls *calls, uint8_t track,
                        const knob_change *change)
{
    const dk_param_id id = change->was->id;
    const knob taken = {id, track, change->value, 0, 0};
    /* the value from before is the way back's once it holds the knob */
    const int at = knob_list_find(&e->back.knobs, id, track);
    const knob back = {id, track, change->value,
                       at < 0 ? change->was->value : e->back.knobs.knobs[at].before, 0};
    const int room = e->taken.count < SNAPSHOT_KNOBS || knob_list_find(&e->taken, id, track) >= 0;
    work.now = e->back;
    if (!room || way_back_hold(&e->back, &back, calls) != 0) {
        absorb(e, calls, track, change);
        return EDIT_SEEN_MAX;
    }
    if (snapshot_store_keep_way_back(calls, e->kit, &e->back) != 0) {
        e->back = work.now;
        absorb(e, calls, track, change);
        return EDIT_SEEN_NO_ROOM;
    }
    knob_list_put(&e->taken, &taken, SNAPSHOT_KNOBS);
    change->was->seen = change->value;
    return EDIT_SEEN_TURN;
}

/* `step`: what a turn does now. */
static edit_seen compare_track(edit *e, const snapshots_calls *calls, uint8_t track, int32_t step)
{
    edit_seen seen = EDIT_SEEN_NOTHING;
    knob_change change;
    uint32_t at = 0;
    while (knob_values_next_change(&e->own, calls, track, &at, &change)) {
        if (step) {
            absorb(e, calls, track, &change);
            continue;
        }
        const edit_seen one = turned(e, calls, track, &change);
        if (one > seen)
            seen = one;
    }
    return seen;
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

/* The tracks that the firmware replaced leave the way back of EDIT, before anything is written for it. */
static int32_t let_go_replaced(edit *e, const snapshots_calls *calls)
{
    uint32_t tracks;
    const int32_t r = current_way_back_release(calls, e->kit, &e->back, &tracks);
    e->replaced |= (uint16_t)tracks;
    return r;
}

/* A bit for each track whose sound is a new one since the begin, or -1 while that is not known: its mark is another one, or the firmware replaced it. */
static int32_t new_sounds(const edit *e, const snapshots_calls *calls)
{
    int32_t bits = e->replaced;
    for (uint8_t track = 0; track < VALUE_TRACKS; track++) {
        uint32_t mark;
        if (sound_of(calls, track, &mark) != 0)
            return -1;
        if (mark != e->sound[track])
            bits |= (int32_t)(1u << track);
    }
    return bits;
}

/* E: the turns of the other tracks go back, the tracks of `changed` are not written, and nothing is saved. */
static int32_t end_by_sound(edit *e, const snapshots_calls *calls, uint32_t changed, int32_t step)
{
    for (uint8_t track = 0; track < VALUE_TRACKS; track++)
        if (!((changed >> track) & 1u))
            compare_track(e, calls, track, step);
    work.now = e->back;
    for (uint8_t track = 0; track < VALUE_TRACKS; track++)
        if ((changed >> track) & 1u)
            way_back_forget_track(&e->back, track);
    const int32_t r = end(e, calls);
    if (r != 0)
        e->back = work.now;
    return r;
}

/* Whether the project still holds the way back of this EDIT: another project does not. 1, 0, or -1 while that is not known. */
static int still_there(const edit *e, const snapshots_calls *calls)
{
    if (snapshot_store_way_back(calls, e->kit, &work.now) != 0)
        return -1;
    const uint32_t stored = snapshot_store_stamp(&work.now);
    return way_back_edit(&work.now) == e->slot && stored == snapshot_store_stamp(&e->back);
}

edit_seen edit_pass(edit *e, const snapshots_calls *calls)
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
    const int32_t released = let_go_replaced(e, calls);
    const int32_t changed = new_sounds(e, calls);
    if (released != 0 || step < 0 || changed < 0)
        return EDIT_SEEN_NOTHING;
    if (changed)
        return end_by_sound(e, calls, (uint32_t)changed, step) == 0 ? EDIT_SEEN_SOUND
                                                                    : EDIT_SEEN_NOTHING;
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
    /* a new sound that EDIT could not end at yet: a later pass ends it (E), so YES and NO write nothing */
    if (there != 1 || step < 0 || let_go_replaced(e, calls) != 0 || new_sounds(e, calls) != 0)
        return DK_E_BUSY;
    for (uint8_t track = 0; track < VALUE_TRACKS; track++)
        if (compare_track(e, calls, track, step) == EDIT_SEEN_NO_ROOM)
            return DK_E_SET_FULL;
    return 0;
}

int32_t edit_save(edit *e, const snapshots_calls *calls)
{
    int32_t r = catch_up(e, calls);
    if (r != 0)
        return r;
    /* the way back is decided before the snapshot is kept: a knob that is not known refuses with nothing saved */
    recall_off(&e->back, calls, &work.plan);
    if (work.plan.refused)
        return work.plan.refused;
    if (e->taken.count)
        r = snapshot_store_keep(calls, e->slot, &e->taken);
    if (r != 0)
        return r;
    r = snapshots_carry_out(calls, e->kit, &work.plan);
    if (r == 0)
        edit_drop(e, calls);
    /* the snapshot is saved already: to say "refused" would not be true */
    return r != 0 && e->taken.count ? EDIT_SAVED : r;
}

int32_t edit_cancel(edit *e, const snapshots_calls *calls)
{
    /* a full project does not stop a cancel: the knob that was turned last stays the hand's */
    const int32_t r = catch_up(e, calls);
    return r == 0 || r == DK_E_SET_FULL ? end(e, calls) : r;
}
