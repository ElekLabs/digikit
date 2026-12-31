/* snapshots: see snapshots.h. */
#include "snapshots.h"

#include <dk/core/status.h>

/* The way back first, then the knobs. A knob that does not take its value back is still to be put back. */
static int32_t carry_out(const snapshots_calls *calls, uint32_t kit, recall *plan)
{
    if (plan->refused)
        return plan->refused;
    const int32_t kept = snapshot_store_keep_way_back(calls, kit, &plan->next);
    if (kept != 0)
        return kept;
    int failed = 0;
    for (int i = 0; i < plan->count; i++) {
        const recall_write *w = &plan->writes[i];
        if (calls->set(w->entry.id, w->entry.track, w->value) != 0 && w->puts_back)
            failed += knob_list_put(&plan->next.knobs, &w->entry) == 0;
    }
    if (failed)
        snapshot_store_keep_way_back(calls, kit, &plan->next);
    return 0;
}

uint8_t snapshots_on(const snapshots_calls *calls)
{
    static way_back now;
    const uint32_t kit = calls->kit();
    if (!kit)
        return 0;
    snapshot_store_way_back(calls, kit, &now);
    return now.knobs.count ? now.slot : 0;
}

void snapshots_settle(const snapshots_calls *calls)
{
    static way_back now;
    static recall plan;
    const uint32_t kit = calls->kit();
    if (!kit)
        return;
    snapshot_store_way_back(calls, kit, &now);
    if (now.slot || !now.knobs.count)
        return;
    recall_off(&now, calls, &plan);
    if (plan.count || plan.next.knobs.count != now.knobs.count)
        carry_out(calls, kit, &plan);
}

snapshots_answer snapshots_press(const snapshots_calls *calls, uint8_t slot)
{
    static way_back now;
    static knob_list snapshot;
    static recall plan;
    snapshots_answer a = {SNAPSHOTS_REFUSED, slot, 0, DK_E_BUSY};
    const uint32_t kit = calls->kit();
    if (!kit)
        return a;
    int broken = 0;
    snapshot_store_way_back(calls, kit, &now);
    snapshot_store_load(calls, slot, &snapshot, &broken);
    const int on = now.knobs.count && now.slot == slot;
    if (!on && !snapshot.count) {
        a.said = broken ? SNAPSHOTS_BROKEN : SNAPSHOTS_EMPTY;
        a.status = 0;
        return a;
    }
    recall_press(&now, slot, &snapshot, calls, &plan);
    a.status = carry_out(calls, kit, &plan);
    if (a.status != 0)
        return a;
    a.missing = plan.missing;
    a.said = on ? SNAPSHOTS_OFF : SNAPSHOTS_ON;
    return a;
}
