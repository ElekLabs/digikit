/* own_values: see own_values.h. The knobs are listed once; a first read of the tracks counts, a second fills. */
#include "own_values.h"

#include <dk/core/status.h>

/* The knobs that there are, listed once for all tracks: a step of the list costs far more than a read. */
#define LIST_MAX 1024

typedef struct knob_ids {
    dk_param_id *ids;
    uint32_t count;
} knob_ids;

static int listed(const knob_ids *list, dk_param_id id)
{
    for (uint32_t i = 0; i < list->count; i++)
        if (list->ids[i].module == id.module && list->ids[i].item == id.item)
            return 1;
    return 0;
}

static int32_t add(knob_ids *list, dk_param_id id)
{
    if (list->count >= LIST_MAX)
        return DK_E_NOMEM;
    list->ids[list->count++] = id;
    return 0;
}

/* The modules' knobs with a value for each track. */
static int32_t list_modules(knob_ids *list, const snapshots_calls *calls)
{
    dk_param_id id = {0, 0};
    int32_t r = calls->next(&id);
    for (; r == 0; r = calls->next(&id))
        if (calls->of_track(id) && add(list, id) != 0)
            return DK_E_NOMEM;
    return r == DK_E_BUSY ? r : 0;
}

/* The device's knobs: from the first one of each track until one that is listed. */
static int32_t list_device(knob_ids *list, const snapshots_calls *calls)
{
    for (uint32_t track = 0; track < OWN_TRACKS; track++) {
        dk_param_id id;
        int32_t r = calls->device_first(track, &id);
        /* a track that digikit may not name, or one without a knob */
        for (; r == 0 && !listed(list, id); r = calls->next(&id))
            if (add(list, id) != 0)
                return DK_E_NOMEM;
        if (r == DK_E_BUSY)
            return r;
    }
    return 0;
}

/* Reads every listed knob of every track into `to` (0: only counts). `*count`: the knobs that are there. */
static int32_t read_all(const knob_ids *list, const snapshots_calls *calls, own_value *to,
                        uint32_t room, uint32_t first[OWN_TRACKS + 1], uint32_t *count)
{
    uint32_t n = 0;
    for (uint32_t track = 0; track < OWN_TRACKS; track++) {
        first[track] = n;
        for (uint32_t i = 0; i < list->count; i++) {
            int32_t value = 0;
            const int32_t r = calls->get(list->ids[i], track, &value);
            if (r == DK_E_BUSY)
                return r;
            /* a knob that this track does not have is none */
            if (r != 0)
                continue;
            if (to && n < room)
                to[n] = (own_value){list->ids[i], (int16_t)value};
            n++;
        }
    }
    first[OWN_TRACKS] = n;
    *count = n;
    return 0;
}

static int32_t read_listed(own_values *own, const knob_ids *list, const snapshots_calls *calls)
{
    uint32_t room = 0, filled = 0;
    int32_t r = read_all(list, calls, 0, 0, own->first, &room);
    if (r != 0)
        return r;
    own_value *to = calls->alloc((room ? room : 1u) * (uint32_t)sizeof *to);
    if (!to)
        return DK_E_NOMEM;
    r = read_all(list, calls, to, room, own->first, &filled);
    if (r == 0 && filled != room)
        r = DK_E_BUSY; /* a knob came or went between the two reads */
    if (r != 0) {
        calls->free(to);
        return r;
    }
    own->entries = to;
    return 0;
}

int32_t own_values_read(own_values *own, const snapshots_calls *calls)
{
    knob_ids list = {0, 0};
    own->entries = 0;
    list.ids = calls->alloc(LIST_MAX * (uint32_t)sizeof *list.ids);
    if (!list.ids)
        return DK_E_NOMEM;
    int32_t r = list_modules(&list, calls);
    if (r == 0)
        r = list_device(&list, calls);
    if (r == 0)
        r = read_listed(own, &list, calls);
    calls->free(list.ids);
    return r;
}

void own_values_free(own_values *own, const snapshots_calls *calls)
{
    if (own->entries)
        calls->free(own->entries);
    own->entries = 0;
}
