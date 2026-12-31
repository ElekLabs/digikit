/* recall: see recall.h. */
#include "recall.h"

#include <dk/core/status.h>

enum reading { READ_OK, READ_MISSING, READ_BUSY };

static enum reading read(const snapshots_calls *calls, const knob *k, int16_t *now, recall *out)
{
    int32_t v = 0;
    const int32_t r = calls->get(k->id, k->track, &v);
    if (r == DK_E_BUSY) {
        out->refused = DK_E_BUSY;
        return READ_BUSY;
    }
    if (r != 0) {
        out->missing++;
        return READ_MISSING;
    }
    *now = (int16_t)v;
    return READ_OK;
}

static void write(recall *out, const knob *entry, int16_t value, int puts_back)
{
    out->writes[out->count++] = (recall_write){*entry, value, (uint8_t)puts_back};
}

static void hold(recall *out, const knob *entry)
{
    if (knob_list_put(&out->next.knobs, entry) != 0)
        out->refused = DK_E_DECL_FULL; /* more knobs than a way back holds */
}

static void begin(recall *out)
{
    out->count = 0;
    out->missing = 0;
    out->refused = 0;
    way_back_clear(&out->next);
}

/* The entries of `now` that `but` does not name. */
static void restore(const way_back *now, const knob_list *but, const snapshots_calls *calls,
                    recall *out)
{
    for (int i = 0; i < now->knobs.count; i++) {
        const knob *k = &now->knobs.knobs[i];
        int16_t current;
        if (but && knob_list_find(but, k->id, k->track) >= 0)
            continue;
        const enum reading r = read(calls, k, &current, out);
        if (r != READ_OK)
            hold(out, k);
        else if (current == k->target && current != k->before)
            write(out, k, k->before, 1);
    }
}

void recall_off(const way_back *now, const snapshots_calls *calls, recall *out)
{
    begin(out);
    restore(now, 0, calls, out);
}

void recall_press(const way_back *now, uint8_t slot, const knob_list *snapshot,
                  const snapshots_calls *calls, recall *out)
{
    if (now->knobs.count && now->slot == slot) {
        recall_off(now, calls, out);
        return;
    }
    begin(out);
    out->next.slot = slot;
    restore(now, snapshot, calls, out);
    for (int i = 0; i < snapshot->count; i++) {
        knob k = snapshot->knobs[i];
        const int was = knob_list_find(&now->knobs, k.id, k.track);
        int16_t current;
        if (read(calls, &k, &current, out) != READ_OK) {
            if (was >= 0)
                hold(out, &now->knobs.knobs[was]);
            continue;
        }
        /* a knob that we hold keeps the value from before us; one that the hand moved keeps the hand's */
        k.before = was >= 0 && now->knobs.knobs[was].target == current
                       ? now->knobs.knobs[was].before
                       : current;
        hold(out, &k);
        if (current != k.target)
            write(out, &k, k.target, 0);
    }
}
