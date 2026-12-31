/* recall: see recall.h. */
#include "recall.h"

static void write(recall *out, const knob *k, int16_t value)
{
    out->writes[out->count++] = (recall_write){k->id, k->track, value};
}

static int read(const snapshots_calls *calls, const knob *k, int16_t *now)
{
    int32_t v = 0;
    if (calls->get(k->id, k->track, &v) != 0)
        return -1;
    *now = (int16_t)v;
    return 0;
}

static void begin(recall *out)
{
    out->count = 0;
    out->missing = 0;
    way_back_clear(&out->next);
}

/* The knobs of `now` that `but` does not name go back to their values from before, where they still hold ours. */
static void restore(const way_back *now, const knob_list *but, const snapshots_calls *calls,
                    recall *out)
{
    for (int i = 0; i < now->knobs.count; i++) {
        const knob *k = &now->knobs.knobs[i];
        int16_t current;
        if (but && knob_list_find(but, k->id, k->track) >= 0)
            continue;
        if (read(calls, k, &current) != 0)
            out->missing++;
        else if (current == k->target && current != k->before)
            write(out, k, k->before);
    }
}

void recall_off(const way_back *now, const snapshots_calls *calls, recall *out)
{
    begin(out);
    restore(now, 0, calls, out);
}

void recall_press(const way_back *now, uint8_t slot, const knob_list *snapshot, uint32_t kit,
                  const snapshots_calls *calls, recall *out)
{
    /* the way back of another kit is that kit's: it is left as it is */
    const int here = now->knobs.count && now->kit == kit;
    if (here && now->slot == slot) {
        recall_off(now, calls, out);
        return;
    }
    begin(out);
    if (here)
        restore(now, snapshot, calls, out);
    out->next.slot = slot;
    out->next.kit = kit;
    for (int i = 0; i < snapshot->count; i++) {
        knob k = snapshot->knobs[i];
        int16_t current;
        if (read(calls, &k, &current) != 0) {
            out->missing++;
            continue;
        }
        const int was = here ? knob_list_find(&now->knobs, k.id, k.track) : -1;
        /* a knob that we hold keeps the value from before us; one that the hand moved keeps the hand's */
        k.before = was >= 0 && now->knobs.knobs[was].target == current
                       ? now->knobs.knobs[was].before
                       : current;
        knob_list_put(&out->next.knobs, &k);
        if (current != k.target)
            write(out, &k, k.target);
    }
}
