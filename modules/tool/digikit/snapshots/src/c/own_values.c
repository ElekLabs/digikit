/* own_values: see own_values.h. A first walk counts, a second fills. */
#include "own_values.h"

#include <dk/core/status.h>

typedef struct walk {
    const snapshots_calls *calls;
    own_value *to; /* 0: only count */
    uint32_t count, room;
} walk;

static int32_t see(walk *w, dk_param_id id, uint32_t track)
{
    int32_t value = 0;
    const int32_t r = w->calls->get(id, track, &value);
    if (r == DK_E_BUSY)
        return r;
    /* a knob that this track does not have is none, and one of the kit is no knob of a track */
    if (r != 0 || !w->calls->of_track(id))
        return 0;
    if (w->to && w->count < w->room)
        w->to[w->count] = (own_value){id, (int16_t)value};
    w->count++;
    return 0;
}

/* The knobs from `id` on, `id` too when `first_too`. */
static int32_t walk_from(walk *w, dk_param_id id, int first_too, uint32_t track)
{
    for (int32_t r = first_too ? 0 : w->calls->next(&id);; r = w->calls->next(&id)) {
        if (r == DK_E_BUSY)
            return r;
        if (r != 0)
            return 0;
        if (see(w, id, track) != 0)
            return DK_E_BUSY;
    }
}

/* The modules' knobs, then the device's. */
static int32_t walk_track(walk *w, uint32_t track)
{
    const dk_param_id none = {0, 0};
    if (walk_from(w, none, 0, track) != 0)
        return DK_E_BUSY;
    dk_param_id device;
    const int32_t r = w->calls->device_first(track, &device);
    if (r == DK_E_BUSY)
        return r;
    /* a track that digikit may not name has no knob of the device */
    return r == 0 ? walk_from(w, device, 1, track) : 0;
}

static int32_t walk_all(walk *w, uint32_t first[OWN_TRACKS + 1])
{
    w->count = 0;
    for (uint32_t track = 0; track < OWN_TRACKS; track++) {
        first[track] = w->count;
        const int32_t r = walk_track(w, track);
        if (r != 0)
            return r;
    }
    first[OWN_TRACKS] = w->count;
    return 0;
}

int32_t own_values_read(own_values *own, const snapshots_calls *calls)
{
    walk w = {calls, 0, 0, 0};
    own->entries = 0;
    int32_t r = walk_all(&w, own->first);
    if (r != 0)
        return r;
    w.room = w.count;
    w.to = calls->alloc((w.room ? w.room : 1u) * (uint32_t)sizeof *w.to);
    if (!w.to)
        return DK_E_NOMEM;
    r = walk_all(&w, own->first);
    if (r == 0 && w.count != w.room)
        r = DK_E_BUSY; /* a module came or went between the two walks */
    if (r != 0) {
        calls->free(w.to);
        return r;
    }
    own->entries = w.to;
    return 0;
}

void own_values_free(own_values *own, const snapshots_calls *calls)
{
    if (own->entries)
        calls->free(own->entries);
    own->entries = 0;
}
