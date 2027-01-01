/* morph: see morph.h. */
#include "morph.h"

#include <dk/core/status.h>

#include "../snapshot/work.h"
#include "morph_plan.h"

/* The ends with their knobs in `work.a` and `work.b`, and the way back of the live kit in `work.now`. */
static int32_t read(const snapshots_calls *calls, snapshot_ends *ends, uint32_t *kit)
{
    int32_t r = snapshot_store_ends(calls, ends);
    if (r != 0)
        return r;
    if (!ends->a || !ends->b)
        return DK_E_STATE;
    *kit = calls->kit();
    if (!*kit)
        return DK_E_BUSY;
    r = snapshot_store_way_back(calls, *kit, &work.now);
    if (r == 0)
        r = snapshot_store_load(calls, ends->a, &work.a);
    if (r == 0)
        r = snapshot_store_load(calls, ends->b, &work.b);
    return r != 0 ? r : work.a.count || work.b.count ? 0 : DK_E_SET_NOKEY;
}

int32_t morph_move(const snapshots_calls *calls, int32_t position)
{
    snapshot_ends ends;
    uint32_t kit;
    int32_t r = read(calls, &ends, &kit);
    if (r != 0)
        return r;
    morph_plan(&work.now, &work.a, &work.b, position, calls, &work.plan);
    r = snapshots_carry_out(calls, kit, &work.plan);
    if (r != 0)
        return r;
    ends.position = (uint16_t)position;
    return snapshot_store_keep_ends(calls, &ends);
}

void morph_pass(morph *m, const snapshots_calls *calls, int editing)
{
    const uint32_t project = calls->project();
    if (!project)
        return;
    if (project != m->project) {
        snapshot_ends ends;
        if (snapshot_store_ends(calls, &ends) != 0)
            return;
        m->project = project;
        m->value = m->applied = ends.position;
        m->status = 0;
        return;
    }
    const int32_t value = m->value;
    if (value == m->applied)
        return;
    if (editing) {
        m->value = m->applied;
        return;
    }
    m->status = morph_move(calls, value);
    if (m->status != DK_E_BUSY)
        m->applied = value;
}

int32_t morph_off(const snapshots_calls *calls)
{
    uint8_t on, broke;
    const int32_t r = snapshots_look(calls, &on, &broke);
    return r != 0 || on != WAY_BACK_MORPH ? r : snapshots_off(calls);
}

int32_t morph_set_end(const snapshots_calls *calls, int is_b, uint8_t slot)
{
    snapshot_ends ends;
    int32_t r = snapshot_store_ends(calls, &ends);
    if (r != 0)
        return r;
    r = morph_off(calls);
    if (r != 0)
        return r;
    uint8_t *set = is_b ? &ends.b : &ends.a, *other = is_b ? &ends.a : &ends.b;
    *set = slot;
    if (*other == slot)
        *other = 0;
    return snapshot_store_keep_ends(calls, &ends);
}
