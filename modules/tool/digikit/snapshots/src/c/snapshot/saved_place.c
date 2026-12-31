/* saved_place: see saved_place.h. */
#include "saved_place.h"

#include <dk/core/status.h>

#include "work.h"

int32_t saved_place_see(const snapshots_calls *calls, uint8_t slot, saved_place_seen *out)
{
    const int32_t r = snapshot_store_mark(calls, slot, &out->mark);
    /* no place of a project: project 0 is none */
    out->project = r == 0 ? calls->project() : 0;
    return r;
}

/* 0 when the place is still the one that was seen. */
static int32_t same(const snapshots_calls *calls, uint8_t slot, const saved_place_seen *seen)
{
    saved_place_seen now;
    const int32_t r = saved_place_see(calls, slot, &now);
    if (r != 0)
        return r;
    return seen->project && now.project == seen->project && now.mark == seen->mark ? 0 : DK_E_BUSY;
}

/* The place gets `knobs`, or is emptied for 0, and then the knobs of `work.plan` are written for `kit`, 0 for none. The plan is made before, so that nothing is
   written when it cannot be. */
static int32_t write_place(const snapshots_calls *calls, uint8_t slot, const knob_list *knobs,
                           uint32_t kit)
{
    const int32_t r =
        knobs ? snapshot_store_keep(calls, slot, knobs) : snapshot_store_clear(calls, slot);
    if (r != 0 || !kit)
        return r;
    return snapshots_carry_out(calls, kit, &work.plan) != 0 ? SAVED_PLACE_STILL_ON : 0;
}

static int32_t change(const snapshots_calls *calls, uint8_t slot, const saved_place_seen *seen,
                      const knob_list *knobs)
{
    uint32_t kit;
    int32_t r = same(calls, slot, seen);
    if (r != 0)
        return r;
    r = snapshots_plan_off(calls, slot, &kit);
    return r != 0 ? r : write_place(calls, slot, knobs, kit);
}

int32_t saved_place_replace(const snapshots_calls *calls, uint8_t slot,
                            const saved_place_seen *seen, const knob_list *knobs)
{
    return change(calls, slot, seen, knobs);
}

int32_t saved_place_clear(const snapshots_calls *calls, uint8_t slot, const saved_place_seen *seen)
{
    return change(calls, slot, seen, 0);
}

int32_t saved_place_remove(const snapshots_calls *calls, uint8_t slot, const saved_place_seen *seen,
                           const knob *gone)
{
    uint32_t kit;
    int32_t r = same(calls, slot, seen);
    if (r != 0)
        return r;
    r = snapshot_store_load(calls, slot, &work.snapshot);
    if (r != 0)
        return r;
    const int at = knob_list_find(&work.snapshot, gone->id, gone->track);
    if (at < 0)
        return 0;
    if (work.snapshot.count == 1)
        return change(calls, slot, seen, 0);
    r = snapshots_plan_let_go(calls, slot, gone->id, gone->track, &kit);
    if (r != 0)
        return r;
    knob_list_remove(&work.snapshot, at);
    return write_place(calls, slot, &work.snapshot, kit);
}
