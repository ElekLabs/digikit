/* saved_place: see saved_place.h. */
#include "saved_place.h"

#include <dk/core/status.h>

#include "work.h"

/* 0 when the place still holds what `seen` marks. */
static int32_t same(const snapshots_calls *calls, uint8_t slot, uint32_t seen)
{
    uint32_t now;
    const int32_t r = snapshot_store_mark(calls, slot, &now);
    if (r != 0)
        return r;
    return now == seen ? 0 : DK_E_BUSY;
}

/* The place still holds what was seen, and it is off in the live kit. */
static int32_t take_over(const snapshots_calls *calls, uint8_t slot, uint32_t seen)
{
    const int32_t r = same(calls, slot, seen);
    return r != 0 ? r : snapshots_put_off(calls, slot);
}

int32_t saved_place_replace(const snapshots_calls *calls, uint8_t slot, uint32_t seen,
                            const knob_list *knobs)
{
    const int32_t r = take_over(calls, slot, seen);
    return r != 0 ? r : snapshot_store_keep(calls, slot, knobs);
}

int32_t saved_place_clear(const snapshots_calls *calls, uint8_t slot, uint32_t seen)
{
    const int32_t r = take_over(calls, slot, seen);
    return r != 0 ? r : snapshot_store_clear(calls, slot);
}

int32_t saved_place_remove(const snapshots_calls *calls, uint8_t slot, const knob *seen)
{
    uint32_t mark;
    int32_t r = snapshot_store_mark(calls, slot, &mark);
    if (r != 0)
        return r;
    r = snapshot_store_load(calls, slot, &work.snapshot);
    if (r != 0)
        return r;
    const int at = knob_list_find(&work.snapshot, seen->id, seen->track);
    if (at < 0)
        return 0;
    if (work.snapshot.knobs[at].target != seen->target)
        return DK_E_BUSY;
    if (work.snapshot.count == 1)
        return saved_place_clear(calls, slot, mark);
    r = snapshots_let_go(calls, slot, seen->id, seen->track);
    if (r != 0)
        return r;
    knob_list_remove(&work.snapshot, at);
    return snapshot_store_keep(calls, slot, &work.snapshot);
}
