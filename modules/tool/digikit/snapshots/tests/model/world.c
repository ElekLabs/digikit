/* world: see world.h. */
#include "world.h"

#include <stdlib.h>
#include <string.h>

#include <dk/core/status.h>

world w;

int world_has(int kit, uint32_t item, uint32_t track)
{
    if (item == 0 || item >= WORLD_ITEMS || track >= WORLD_TRACKS)
        return 0;
    if (item <= WORLD_COMMON)
        return 1;
    const uint32_t machine = w.live.machine[kit][track];
    if (machine && w.unloaded)
        return 0;
    return (item - WORLD_COMMON - 1) / WORLD_OWN == machine;
}

int32_t world_get(dk_param_id id, uint32_t track, int32_t *value)
{
    if (w.busy_knobs)
        return DK_E_BUSY;
    if (!world_has(w.kit, id.item, track))
        return DK_E_NOT_FOUND;
    *value = w.live.value[w.kit][track][id.item];
    return 0;
}

int32_t world_set(dk_param_id id, uint32_t track, int32_t value)
{
    if (w.busy_knobs)
        return DK_E_BUSY;
    if (!world_has(w.kit, id.item, track))
        return DK_E_NOT_FOUND;
    if (w.on_set)
        w.on_set(id.item, track, value);
    w.live.value[w.kit][track][id.item] = (int16_t)value;
    return 0;
}

static world_setting *find(const char *key)
{
    for (int i = 0; i < WORLD_KEYS; i++)
        if (!strcmp(w.live.settings[i].key, key))
            return &w.live.settings[i];
    return 0;
}

int32_t world_load(const char *key, void *out, uint32_t cap)
{
    if (w.busy_store)
        return DK_E_BUSY;
    const world_setting *s = find(key);
    if (w.bad_store && key[0] == 'w' && s) {
        memset(out, 0xff, 4);
        return 4;
    }
    if (!s)
        return DK_E_SET_NOKEY;
    if (s->len > cap)
        return DK_E_SET_VALUE;
    memcpy(out, s->bytes, s->len);
    return (int32_t)s->len;
}

int32_t world_save(const char *key, const void *value, uint32_t len)
{
    world_setting *s = find(key);
    /* a full project still takes what does not make it larger */
    if (w.full && (!s || len > s->len))
        return DK_E_SET_FULL;
    if (!s)
        s = find("");
    if (!s || len > WORLD_BYTES)
        abort();
    memset(s, 0, sizeof *s);
    strcpy(s->key, key);
    memcpy(s->bytes, value, len);
    s->len = len;
    return 0;
}

int32_t world_remove(const char *key)
{
    world_setting *s = find(key);
    if (!s)
        return DK_E_SET_NOKEY;
    memset(s, 0, sizeof *s);
    return 0;
}

int32_t world_next(dk_param_id *p)
{
    if (!p->module && !p->item)
        *p = (dk_param_id){1, 1};
    else if (p->item + 1u < WORLD_ITEMS)
        p->item++;
    else
        return DK_E_NOT_FOUND;
    return 0;
}

int32_t world_device_first(uint32_t track, dk_param_id *out)
{
    (void)out;
    return track < WORLD_TRACKS ? DK_E_NOT_FOUND : DK_E_RANGE;
}

int world_of_track(dk_param_id id)
{
    (void)id;
    return 1;
}

void *world_alloc(uint32_t bytes)
{
    if (w.no_memory)
        return 0;
    w.blocks++;
    return malloc(bytes);
}

void world_free(void *block)
{
    w.blocks--;
    free(block);
}

int32_t world_selected(void)
{
    return w.selected;
}

int32_t world_step(void)
{
    /* 1: live recording, 2: a TRIG is held */
    return w.recording ? 1 : w.trig_held ? 2 : 0;
}

int32_t world_pattern(void)
{
    return w.kit;
}

uint32_t world_kit(void)
{
    return 100u + (uint32_t)w.kit;
}
