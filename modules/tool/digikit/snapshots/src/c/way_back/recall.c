/* recall: see recall.h. */
#include "recall.h"

#include <dk/core/status.h>

#include "../rules/rules.h"

static rules_knob look(const snapshots_calls *calls, const knob *k, int16_t *current, recall *out)
{
    int32_t v = 0;
    const int32_t r = calls->get(k->id, k->track, &v);
    const rules_knob seen = rules_read(r);
    if (seen == RULES_UNKNOWN)
        out->refused = r;
    else if (seen == RULES_MISSING)
        out->missing++;
    else
        *current = (int16_t)v;
    return seen;
}

static void write(recall *out, const knob *entry, int16_t value, int16_t was, int puts_back)
{
    out->writes[out->count++] = (recall_write){*entry, value, was, (uint8_t)puts_back, 0};
}

static void hold(recall *out, const knob *entry, const snapshots_calls *calls)
{
    if (way_back_hold(&out->next, entry, calls) != 0)
        out->refused = DK_E_DECL_FULL;
}

static void recall_clear(recall *out)
{
    out->count = 0;
    out->missing = 0;
    out->refused = 0;
    way_back_clear(&out->next);
}

/* The entries of `now` that `but` does not name. */
static void recall_restore(const way_back *now, const knob_list *but, const snapshots_calls *calls,
                           recall *out)
{
    for (int i = 0; i < now->knobs.count; i++) {
        const knob *k = &now->knobs.knobs[i];
        int16_t current;
        if (but && knob_list_find(but, k->id, k->track) >= 0)
            continue;
        if (look(calls, k, &current, out) != RULES_HERE)
            hold(out, k, calls);
        else if (rules_ours(current, k) && current != k->before)
            write(out, k, k->before, current, 1);
    }
}

void recall_off(const way_back *now, const snapshots_calls *calls, recall *out)
{
    recall_clear(out);
    recall_restore(now, 0, calls, out);
}

void recall_release(const way_back *now, dk_param_id id, uint8_t track,
                    const snapshots_calls *calls, recall *out)
{
    recall_clear(out);
    out->next.slot = now->slot;
    out->next.edit = now->edit;
    for (int i = 0; i < now->knobs.count; i++)
        knob_list_put(&out->next.knobs, &now->knobs.knobs[i]);
    const int at = knob_list_find(&now->knobs, id, track);
    if (at < 0)
        return;
    const knob k = now->knobs.knobs[at];
    int16_t current;
    if (look(calls, &k, &current, out) != RULES_HERE)
        return;
    way_back_forget(&out->next, id, track);
    if (rules_ours(current, &k) && current != k.before)
        write(out, &k, k.before, current, 1);
}

void recall_on(const way_back *now, uint8_t slot, const knob_list *snapshot,
               const snapshots_calls *calls, recall *out)
{
    recall_clear(out);
    out->next.slot = slot;
    recall_restore(now, snapshot, calls, out);
    for (int i = 0; i < snapshot->count; i++) {
        knob k = snapshot->knobs[i];
        const int at = knob_list_find(&now->knobs, k.id, k.track);
        const knob *held = at >= 0 ? &now->knobs.knobs[at] : 0;
        int16_t current;
        if (look(calls, &k, &current, out) != RULES_HERE) {
            if (held)
                hold(out, held, calls);
            continue;
        }
        k.before = rules_before(current, held);
        hold(out, &k, calls);
        if (current != k.target)
            write(out, &k, k.target, current, 0);
    }
}
