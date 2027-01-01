/* world: see world.h. */
#include "world.h"

#include <stdlib.h>
#include <string.h>

#include <dk/core/status.h>

world w;

dk_param_id world_id(uint32_t item)
{
    return (dk_param_id){item <= WORLD_COMMON ? 2u : 1u, item};
}

int32_t world_sound_mark(uint32_t track, uint32_t *mark)
{
    if (w.busy_knobs)
        return DK_E_BUSY;
    if (track >= WORLD_TRACKS)
        return DK_E_RANGE;
    *mark = 1u + w.live.name[w.kit][track] * 4u + w.live.machine[w.kit][track];
    return 0;
}

/* A kit of `world_kit` to its place. */
static uint32_t place(uint32_t kit)
{
    return (kit - 100u) % WORLD_KITS;
}

int32_t world_replaced(uint32_t kit, uint32_t *tracks)
{
    if (w.busy_knobs)
        return DK_E_BUSY;
    *tracks = w.replaced[place(kit)];
    return 0;
}

int32_t world_replaced_take(uint32_t kit, uint32_t tracks)
{
    if (w.busy_knobs)
        return DK_E_BUSY;
    w.replaced[place(kit)] &= ~tracks;
    return 0;
}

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
    if (w.fail_write) {
        w.fail_write = 0;
        w.failed_item = id.item;
        w.failed_track = (int)track;
        return DK_E_BUSY;
    }
    if (w.on_set)
        w.on_set(id.item, track, value);
    w.live.value[w.kit][track][id.item] = (int16_t)value;
    return 0;
}

static world_setting *find(const char *key)
{
    for (int i = 0; i < WORLD_KEYS; i++)
        /* the first bytes first: this search is a fifth of the model's time */
        if (w.live.settings[i].key[0] == key[0] && !strcmp(w.live.settings[i].key, key))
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

/* 1 for the write that `fail_second` hits. */
static int second_write(void)
{
    if (!w.fail_second || ++w.writes != 2)
        return 0;
    w.fail_second = 0;
    return 1;
}

int32_t world_save(const char *key, const void *value, uint32_t len)
{
    if (second_write())
        return DK_E_BUSY;
    if (w.busy_place && key[0] == 's')
        return DK_E_BUSY;
    world_setting *s = find(key);
    /* a full project still takes what does not make it larger */
    if ((w.full || w.packed) && (!s || len > s->len))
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
    /* a removal of nothing is no write */
    if (s && second_write())
        return DK_E_BUSY;
    if (w.busy_place && key[0] == 's')
        return DK_E_BUSY;
    if (!s)
        return DK_E_SET_NOKEY;
    memset(s, 0, sizeof *s);
    return 0;
}

/* The modules' knobs from the start; from a device knob on, the device's. */
int32_t world_next(dk_param_id *p)
{
    if (!p->module && !p->item)
        *p = world_id(WORLD_COMMON + 1);
    else if (p->item + 1u < (p->module == 2 ? WORLD_COMMON + 1u : WORLD_ITEMS))
        p->item++;
    else
        return DK_E_NOT_FOUND;
    return 0;
}

int32_t world_device_first(uint32_t track, dk_param_id *out)
{
    if (track >= WORLD_TRACKS)
        return DK_E_RANGE;
    *out = world_id(1);
    return 0;
}

int world_choice(uint32_t item)
{
    return item % 4 == 0;
}

int32_t world_info(dk_param_id id, dk_param_info_t *out)
{
    memset(out, 0, sizeof *out);
    out->flags = world_choice(id.item) ? DK_PARAM_INFO_CHOICE : 0;
    out->scope = DK_PARAM_SCOPE_TRACK;
    return 0;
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
    /* 1: live recording, 2: a TRIG is held in grid recording */
    return w.recording ? 1 : w.trig_held && w.grid ? 2 : 0;
}

int32_t world_pattern(void)
{
    return w.kit;
}

uint32_t world_kit(void)
{
    return 100u + (uint32_t)w.kit;
}

uint32_t world_project_number(void)
{
    return w.live.number;
}
