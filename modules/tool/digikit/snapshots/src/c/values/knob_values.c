/* knob_values: see knob_values.h. The knobs are listed once for a read of several tracks; a first pass over a track counts, a second fills. */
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

/* The modules' knobs with a value for each track, then the device's knobs: from the first one of each track until one that is listed. */
static int32_t list_knobs(knob_ids *list, const snapshots_calls *calls, uint16_t tracks)
{
    dk_param_id id = {0, 0};
    int32_t r = calls->next(&id);
    for (; r == 0; r = calls->next(&id))
        if (calls->of_track(id) && add(list, id) != 0)
            return DK_E_NOMEM;
    if (r == DK_E_BUSY)
        return r;
    for (uint32_t track = 0; track < VALUE_TRACKS; track++) {
        if (!((tracks >> track) & 1u))
            continue;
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

void knob_values_drop_track(knob_values *values, const snapshots_calls *calls, uint8_t track)
{
    if (values->entries[track])
        calls->free(values->entries[track]);
    values->entries[track] = 0;
    values->count[track] = 0;
    values->tracks &= (uint16_t)~(1u << track);
}

static const knob_value *find(const knob_value *entries, uint32_t count, dk_param_id id)
{
    for (uint32_t i = 0; i < count; i++)
        if (same(entries[i].id, id))
            return &entries[i];
    return 0;
}

/* The knobs that the old block holds keep their entry: those listed anew take it over, those that are not there now are added. */
static uint32_t carry(const knob_value *old, uint32_t old_count, knob_value *to, uint32_t count)
{
    uint32_t n = count;
    for (uint32_t i = 0; i < old_count; i++) {
        knob_value *now = (knob_value *)find(to, count, old[i].id);
        if (now) {
            *now = old[i];
        } else {
            to[n] = old[i];
            to[n++].gone = 1;
        }
    }
    return n;
}

static int32_t fill_track(knob_values *values, const knob_ids *list, const snapshots_calls *calls,
                          uint8_t track)
{
    const uint32_t old = values->count[track];
    uint32_t room = 0, filled = 0;
    int32_t r = read_listed(list, calls, track, 0, 0, &room);
    if (r != 0)
        return r;
    knob_value *to = 0;
    if (room + old) {
        to = calls->alloc((room + old) * (uint32_t)sizeof *to);
        if (!to)
            return DK_E_NOMEM;
        r = read_listed(list, calls, track, to, room, &filled);
        if (r == 0 && filled != room)
            r = DK_E_BUSY; /* a knob came or went between the two passes */
        if (r != 0) {
            calls->free(to);
            return r;
        }
        room = carry(values->entries[track], old, to, room);
    }
    knob_values_drop_track(values, calls, track);
    values->entries[track] = to;
    values->count[track] = (uint16_t)room;
    values->tracks |= (uint16_t)(1u << track);
    return 0;
}

static int32_t fill(knob_values *values, const snapshots_calls *calls, uint16_t tracks)
{
    knob_ids list = {0, 0};
    list.ids = calls->alloc(LIST_MAX * (uint32_t)sizeof *list.ids);
    if (!list.ids)
        return DK_E_NOMEM;
    int32_t r = list_knobs(&list, calls, tracks);
    for (uint32_t track = 0; r == 0 && track < VALUE_TRACKS; track++)
        if ((tracks >> track) & 1u)
            r = fill_track(values, &list, calls, (uint8_t)track);
    calls->free(list.ids);
    return r;
}

int32_t knob_values_read(knob_values *values, const snapshots_calls *calls, uint16_t tracks)
{
    knob_values_free(values, calls);
    const int32_t r = fill(values, calls, tracks);
    if (r != 0)
        knob_values_free(values, calls);
    return r;
}

int32_t knob_values_read_track(knob_values *values, const snapshots_calls *calls, uint8_t track)
{
    return fill(values, calls, (uint16_t)(1u << track));
}

int knob_values_changed(knob_values *values, const snapshots_calls *calls, uint8_t track,
                        knob_change out[RULES_MANY], int *left)
{
    int n = 0;
    for (uint32_t i = 0; i < values->count[track] && n < RULES_MANY; i++) {
        knob_value *was = &values->entries[track][i];
        int32_t value = 0;
        const rules_knob there = rules_read(calls->get(was->id, track, &value));
        if (there == RULES_MISSING) {
            *left |= !was->gone;
            was->gone = 1;
        } else if (there == RULES_HERE && was->gone) {
            was->value = was->seen = (int16_t)value;
            was->gone = 0;
        } else if (there == RULES_HERE && (int16_t)value != was->seen) {
            out[n++] = (knob_change){was, (int16_t)value};
        }
    }
    return n;
}

knob_value *knob_values_find(const knob_values *values, uint8_t track, dk_param_id id)
{
    return (knob_value *)find(values->entries[track], values->count[track], id);
}

void knob_values_free(knob_values *values, const snapshots_calls *calls)
{
    for (uint32_t track = 0; track < VALUE_TRACKS; track++)
        knob_values_drop_track(values, calls, (uint8_t)track);
}
