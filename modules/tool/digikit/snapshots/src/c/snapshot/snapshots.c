/* snapshots: see snapshots.h. */
#include "snapshots.h"

#include <dk/core/status.h>

#include "current_way_back.h"
#include "work.h"

/* Keeps in the way back the knobs that are put back, until each has taken its value: after the writes it does not grow, and the store has the room for it (G). One
   with no place among the 48 is let go. */
static void hold_put_backs(recall *plan)
{
    for (int i = 0; i < plan->count; i++)
        if (plan->writes[i].puts_back)
            knob_list_put(&plan->next.knobs, &plan->writes[i].entry, way_back_room(&plan->next));
}

/* After the writes: a knob that is put back leaves the way back, and one that did not take a value stays with what it holds. */
static void settle_writes(const snapshots_calls *calls, uint32_t kit, recall *plan)
{
    int changed = 0;
    for (int i = 0; i < plan->count; i++) {
        recall_write *w = &plan->writes[i];
        if (w->done && w->puts_back) {
            changed |= way_back_forget(&plan->next, w->entry.id, w->entry.track);
        } else if (!w->done && !w->puts_back) {
            w->entry.target = w->was;
            knob_list_put(&plan->next.knobs, &w->entry, way_back_room(&plan->next));
            changed = 1;
        }
    }
    if (changed)
        snapshot_store_keep_way_back(calls, kit, &plan->next);
}

/* The one place that writes a knob. */
int32_t snapshots_carry_out(const snapshots_calls *calls, uint32_t kit, recall *plan)
{
    if (plan->refused)
        return plan->refused;
    hold_put_backs(plan);
    const int32_t kept = snapshot_store_keep_way_back(calls, kit, &plan->next);
    if (kept != 0)
        return kept;
    for (int i = 0; i < plan->count; i++) {
        recall_write *w = &plan->writes[i];
        w->done = calls->set(w->entry.id, w->entry.track, w->value) == 0;
    }
    settle_writes(calls, kit, plan);
    return 0;
}

/* The live kit and its way back in `work.now`, for a call that may write; 0, or why that may not be. */
static int32_t live(const snapshots_calls *calls, uint32_t *kit)
{
    *kit = calls->kit();
    return *kit ? current_way_back_read(calls, *kit, &work.now) : DK_E_BUSY;
}

int32_t snapshots_look(const snapshots_calls *calls, uint8_t *on, uint8_t *broke)
{
    /* a look writes nothing, also not for a replaced sound: the timer or the next key sees to that */
    const uint32_t kit = calls->kit();
    const int32_t r = kit ? snapshot_store_way_back(calls, kit, &work.now) : DK_E_BUSY;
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

/* The live way back in `work.now`; `*on`: whether the knobs there hang on snapshot `slot`: it is on, or MORPH is and the snapshot is one of its ends. */
static int32_t live_on(const snapshots_calls *calls, uint8_t slot, uint32_t *kit, int *on)
{
    int32_t r = live(calls, kit);
    *on = r == 0 && way_back_on(&work.now) == slot;
    if (r == 0 && way_back_on(&work.now) == WAY_BACK_MORPH) {
        snapshot_ends ends;
        r = snapshot_store_ends(calls, &ends);
        *on = r == 0 && (ends.a == slot || ends.b == slot);
    }
    return r;
}

/* The plan in `work.plan` is for `*kit`, which is 0 when snapshot `slot` is not on. 0, or why nothing may be written. */
static int32_t planned(int32_t live_status, int on, uint32_t *kit)
{
    if (!on) {
        *kit = 0;
        return live_status;
    }
    return work.plan.refused;
}

int32_t snapshots_plan_off(const snapshots_calls *calls, uint8_t slot, uint32_t *kit)
{
    int on;
    const int32_t r = live_on(calls, slot, kit, &on);
    if (on)
        recall_off(&work.now, calls, &work.plan);
    return planned(r, on, kit);
}

int32_t snapshots_plan_let_go(const snapshots_calls *calls, uint8_t slot, dk_param_id id,
                              uint8_t track, uint32_t *kit)
{
    int on;
    const int32_t r = live_on(calls, slot, kit, &on);
    /* under MORPH a change of an end puts all of it off */
    if (on && way_back_on(&work.now) == WAY_BACK_MORPH)
        recall_off(&work.now, calls, &work.plan);
    else if (on)
        recall_release(&work.now, id, track, calls, &work.plan);
    return planned(r, on, kit);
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
