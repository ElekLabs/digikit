/* snapshots: see snapshots.h. */
#include "snapshots.h"

#include <dk/core/status.h>

#include "work.h"

/* A write that failed: the way back keeps what the knob still holds, so that the knob can yet be put back. While the project takes no write of an entry that comes
   back to the way back, it is not kept. */
static void keep_failed(const snapshots_calls *calls, uint32_t kit, recall *plan)
{
    int failed = 0;
    for (int i = 0; i < plan->count; i++) {
        recall_write *w = &plan->writes[i];
        if (w->done)
            continue;
        w->entry.target = w->was;
        failed += way_back_hold(&plan->next, &w->entry, calls) == 0;
    }
    if (!failed || snapshot_store_keep_way_back(calls, kit, &plan->next) == 0)
        return;
    for (int i = 0; i < plan->count; i++) {
        const recall_write *w = &plan->writes[i];
        if (!w->done && w->puts_back)
            way_back_forget(&plan->next, w->entry.id, w->entry.track);
    }
    snapshot_store_keep_way_back(calls, kit, &plan->next);
}

/* The one place that writes a knob. */
int32_t snapshots_carry_out(const snapshots_calls *calls, uint32_t kit, recall *plan)
{
    if (plan->refused)
        return plan->refused;
    const int32_t kept = snapshot_store_keep_way_back(calls, kit, &plan->next);
    if (kept != 0)
        return kept;
    for (int i = 0; i < plan->count; i++) {
        recall_write *w = &plan->writes[i];
        w->done = calls->set(w->entry.id, w->entry.track, w->value) == 0;
    }
    keep_failed(calls, kit, plan);
    return 0;
}

/* The live kit and its way back in `work.now`; 0, or why they are not known. */
static int32_t live(const snapshots_calls *calls, uint32_t *kit)
{
    *kit = calls->kit();
    return *kit ? snapshot_store_way_back(calls, *kit, &work.now) : DK_E_BUSY;
}

int32_t snapshots_look(const snapshots_calls *calls, uint8_t *on, uint8_t *broke)
{
    uint32_t kit;
    const int32_t r = live(calls, &kit);
    *on = r ? 0 : way_back_on(&work.now);
    *broke = r || !work.now.knobs.count ? 0 : way_back_edit(&work.now);
    return r;
}

int32_t snapshots_off(const snapshots_calls *calls)
{
    uint32_t kit;
    const int32_t r = live(calls, &kit);
    if (r != 0 || way_back_empty(&work.now))
        return r;
    recall_off(&work.now, calls, &work.plan);
    return snapshots_carry_out(calls, kit, &work.plan);
}

void snapshots_settle(const snapshots_calls *calls)
{
    uint32_t kit;
    if (live(calls, &kit) != 0)
        return;
    /* an EDIT that broke off with no knob turned left nothing to put back */
    if (way_back_edit(&work.now) && !work.now.knobs.count) {
        work.now.edit = 0;
        snapshot_store_keep_way_back(calls, kit, &work.now);
        return;
    }
    if (!way_back_waits(&work.now))
        return;
    recall_off(&work.now, calls, &work.plan);
    if (work.plan.count || work.plan.next.knobs.count != work.now.knobs.count)
        snapshots_carry_out(calls, kit, &work.plan);
}

snapshots_answer snapshots_press(const snapshots_calls *calls, uint8_t slot)
{
    snapshots_answer a = {SNAPSHOTS_REFUSED, slot, 0, 0};
    uint32_t kit;
    a.status = live(calls, &kit);
    if (a.status != 0)
        return a;
    const int off = way_back_on(&work.now) == slot;
    if (off) {
        recall_off(&work.now, calls, &work.plan);
    } else {
        a.status = snapshot_store_load(calls, slot, &work.snapshot);
        if (a.status != 0) {
            a.said = a.status == DK_E_SET_VALUE ? SNAPSHOTS_BROKEN : SNAPSHOTS_REFUSED;
            return a;
        }
        if (!work.snapshot.count) {
            a.said = SNAPSHOTS_EMPTY;
            return a;
        }
        recall_on(&work.now, slot, &work.snapshot, calls, &work.plan);
    }
    a.status = snapshots_carry_out(calls, kit, &work.plan);
    if (a.status != 0)
        return a;
    a.missing = work.plan.missing;
    a.said = off ? SNAPSHOTS_OFF : SNAPSHOTS_ON;
    return a;
}
