/* knob_values: see knob_values.h. The knobs are listed once for all tracks; a first pass over a track counts, a second fills. */
#include "knob_values.h"

#include <dk/core/status.h>

/* The knobs that there are: a step of the list costs far more than a read. */
#define LIST_MAX 1024

typedef struct knob_ids {
    dk_param_id *ids;
    uint32_t count;
} knob_ids;

static int same(dk_param_id a, dk_param_id b)
{
    return a.module == b.module && a.item == b.item;
}

static int listed(const knob_ids *list, dk_param_id id)
{
    for (uint32_t i = 0; i < list->count; i++)
        if (same(list->ids[i], id))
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

static int of_track(const snapshots_calls *calls, dk_param_id id)
{
    dk_param_info_t info;
    return calls->info(id, &info) == 0 && info.scope == DK_PARAM_SCOPE_TRACK;
}

/* The modules' knobs with a value for each track, then the device's knobs: from the first one of each track until one that is listed. */
static int32_t list_knobs(knob_ids *list, const snapshots_calls *calls)
{
    dk_param_id id = {0, 0};
    int32_t r = calls->next(&id);
    for (; r == 0; r = calls->next(&id))
        if (of_track(calls, id) && add(list, id) != 0)
            return DK_E_NOMEM;
    if (r == DK_E_BUSY)
        return r;
    for (uint32_t track = 0; track < VALUE_TRACKS; track++) {
        r = calls->device_first(track, &id);
        /* a track that digikit may not name, or one without a knob */
        for (; r == 0 && !listed(list, id); r = calls->next(&id))
            if (add(list, id) != 0)
                return DK_E_NOMEM;
        if (r == DK_E_BUSY)
            return r;
    }
    return 0;
}

/* The listed knobs that `track` has, into `to` when it holds them; their number in `*count`. */
static int32_t read_listed(const knob_ids *list, const snapshots_calls *calls, uint8_t track,
                           knob_value *to, uint32_t room, uint32_t *count)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < list->count; i++) {
        int32_t value = 0;
        const int32_t r = calls->get(list->ids[i], track, &value);
        const rules_knob seen = rules_read(r);
        if (seen == RULES_UNKNOWN)
            return r;
        if (seen == RULES_MISSING)
            continue;
        if (n < room)
            to[n] = (knob_value){list->ids[i], (int16_t)value, (int16_t)value, 0};
        n++;
    }
    *count = n;
    return 0;
}

static int32_t fill_track(knob_values *values, const knob_ids *list, const snapshots_calls *calls,
                          uint8_t track)
{
    uint32_t room = 0, filled = 0;
    int32_t r = read_listed(list, calls, track, 0, 0, &room);
    if (r != 0 || !room)
        return r;
    knob_value *to = calls->alloc(room * (uint32_t)sizeof *to);
    if (!to)
        return DK_E_NOMEM;
    values->entries[track] = to;
    r = read_listed(list, calls, track, to, room, &filled);
    if (r == 0 && filled != room)
        r = DK_E_BUSY; /* a knob came or went between the two passes */
    values->count[track] = (uint16_t)room;
    return r;
}

static int32_t fill(knob_values *values, const snapshots_calls *calls)
{
    knob_ids list = {0, 0};
    list.ids = calls->alloc(LIST_MAX * (uint32_t)sizeof *list.ids);
    if (!list.ids)
        return DK_E_NOMEM;
    int32_t r = list_knobs(&list, calls);
    for (uint32_t track = 0; r == 0 && track < VALUE_TRACKS; track++)
        r = fill_track(values, &list, calls, (uint8_t)track);
    calls->free(list.ids);
    return r;
}

int32_t knob_values_read(knob_values *values, const snapshots_calls *calls)
{
    knob_values_free(values, calls);
    const int32_t r = fill(values, calls);
    if (r != 0)
        knob_values_free(values, calls);
    return r;
}

int knob_values_next_change(knob_values *values, const snapshots_calls *calls, uint8_t track,
                            uint32_t *at, knob_change *out)
{
    while (*at < values->count[track]) {
        knob_value *was = &values->entries[track][(*at)++];
        int32_t value = 0;
        const rules_knob there = rules_read(calls->get(was->id, track, &value));
        if (there == RULES_MISSING) {
            was->gone = 1;
        } else if (there == RULES_HERE && was->gone) {
            was->value = was->seen = (int16_t)value;
            was->gone = 0;
        } else if (there == RULES_HERE && (int16_t)value != was->seen) {
            *out = (knob_change){was, (int16_t)value};
            return 1;
        }
    }
    return 0;
}

knob_value *knob_values_find(const knob_values *values, uint8_t track, dk_param_id id)
{
    for (uint32_t i = 0; i < values->count[track]; i++)
        if (same(values->entries[track][i].id, id))
            return &values->entries[track][i];
    return 0;
}

void knob_values_free(knob_values *values, const snapshots_calls *calls)
{
    for (uint32_t track = 0; track < VALUE_TRACKS; track++) {
        if (values->entries[track])
            calls->free(values->entries[track]);
        values->entries[track] = 0;
        values->count[track] = 0;
    }
}
