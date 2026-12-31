/* watch: see watch.h. */
#include "watch.h"

#include "../snapshot/snapshots.h"
#include "../snapshot/work.h"

void watch_drop(watch *w, const snapshots_calls *calls)
{
    knob_values_free(&w->seen, calls);
    w->kit = 0;
    w->stamp = 0;
}

/* One track of the way back in `work.now`: 1 when its content is new, and then its way back has ended there. */
static int look(watch *w, const snapshots_calls *calls, uint8_t track)
{
    knob_change changes[RULES_MANY];
    int left = 0;
    const int n = knob_values_changed(&w->seen, calls, track, changes, &left);
    if (rules_new_content(n)) {
        way_back_forget_track(&work.now, track);
        return 1;
    }
    for (int i = 0; i < n; i++)
        changes[i].was->seen = changes[i].value;
    return 0;
}

/* The tracks that are due: all, or the selected one and the next in turn. The ways back that new content ended are kept at once; while the project takes no
   write, the look stays as it was and the next one tries again. */
static void judge(watch *w, const snapshots_calls *calls, int all)
{
    const int32_t selected = calls->selected_track();
    do
        w->next = (uint8_t)((w->next + 1u) % VALUE_TRACKS);
    while (w->seen.tracks && !((w->seen.tracks >> w->next) & 1u));
    uint16_t ended = 0;
    for (uint8_t track = 0; track < VALUE_TRACKS; track++)
        if ((w->seen.tracks >> track) & 1u && (all || track == w->next || track == selected) &&
            look(w, calls, track))
            ended |= (uint16_t)(1u << track);
    if (!ended || snapshot_store_keep_way_back(calls, w->kit, &work.now) != 0)
        return;
    w->stamp = snapshot_store_stamp(&work.now);
    for (uint8_t track = 0; track < VALUE_TRACKS; track++)
        if ((ended >> track) & 1u)
            knob_values_drop_track(&w->seen, calls, track);
}

static uint16_t tracks_of(const way_back *back)
{
    uint16_t tracks = 0;
    for (int i = 0; i < back->knobs.count; i++)
        tracks |= (uint16_t)(1u << back->knobs.knobs[i].track);
    return tracks;
}

static void pass(watch *w, const snapshots_calls *calls, int all)
{
    const uint32_t kit = calls->kit();
    if (!kit || snapshot_store_way_back(calls, kit, &work.now) != 0)
        return;
    if (way_back_empty(&work.now)) {
        watch_drop(w, calls);
        return;
    }
    const uint32_t stamp = snapshot_store_stamp(&work.now);
    if (kit != w->kit || stamp != w->stamp) {
        watch_drop(w, calls);
        if (knob_values_read(&w->seen, calls, tracks_of(&work.now)) == 0) {
            w->kit = kit;
            w->stamp = stamp;
        }
    } else {
        judge(w, calls, all);
    }
    snapshots_settle(calls);
}

void watch_pass(watch *w, const snapshots_calls *calls)
{
    pass(w, calls, 0);
}

void watch_catch_up(watch *w, const snapshots_calls *calls)
{
    pass(w, calls, 1);
}
