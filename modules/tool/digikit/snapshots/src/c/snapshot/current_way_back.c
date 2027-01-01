/* current_way_back: see current_way_back.h. */
#include "current_way_back.h"

#include "work.h"

int32_t current_way_back_release(const snapshots_calls *calls, uint32_t kit, way_back *back,
                                 uint32_t *tracks)
{
    uint32_t marked = 0;
    *tracks = 0;
    const int32_t r = calls->replaced(kit, &marked);
    if (r != 0 || !marked)
        return r;
    /* in the list of the plan, which is made after this: `back` changes only when the saved one did */
    work.plan.next = *back;
    if (way_back_let_go(&work.plan.next, marked)) {
        const int32_t kept = snapshot_store_keep_way_back(calls, kit, &work.plan.next);
        if (kept != 0)
            return kept;
        *back = work.plan.next;
    }
    *tracks = marked;
    return calls->replaced_take(kit, marked);
}

int32_t current_way_back_read(const snapshots_calls *calls, uint32_t kit, way_back *back)
{
    uint32_t tracks;
    const int32_t r = snapshot_store_way_back(calls, kit, back);
    return r != 0 ? r : current_way_back_release(calls, kit, back, &tracks);
}
