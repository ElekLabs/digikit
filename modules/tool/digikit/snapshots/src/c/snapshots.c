/* snapshots: see snapshots.h. */
#include "snapshots.h"

void snapshots_write(const snapshots_calls *calls, const recall *plan)
{
    for (int i = 0; i < plan->count; i++)
        calls->set(plan->writes[i].id, plan->writes[i].track, plan->writes[i].value);
}

uint8_t snapshots_on(const snapshots_calls *calls)
{
    static way_back now;
    snapshot_store_way_back(calls, &now);
    return now.knobs.count && now.kit == calls->kit() ? now.slot : 0;
}

snapshots_answer snapshots_press(const snapshots_calls *calls, uint8_t slot)
{
    static way_back now;
    static knob_list snapshot;
    static recall plan;
    snapshots_answer a = {SNAPSHOTS_ON, slot, 0, 0};
    int broken = 0;
    snapshot_store_way_back(calls, &now);
    snapshot_store_load(calls, slot, &snapshot, &broken);
    const int on = now.knobs.count && now.slot == slot && now.kit == calls->kit();
    if (!on && !snapshot.count) {
        a.said = broken ? SNAPSHOTS_BROKEN : SNAPSHOTS_EMPTY;
        return a;
    }
    recall_press(&now, slot, &snapshot, calls->kit(), calls, &plan);
    a.status = snapshot_store_keep_way_back(calls, &plan.next);
    if (a.status != 0) {
        a.said = SNAPSHOTS_REFUSED;
        return a;
    }
    snapshots_write(calls, &plan);
    a.missing = plan.missing;
    a.said = on ? SNAPSHOTS_OFF : SNAPSHOTS_ON;
    return a;
}
