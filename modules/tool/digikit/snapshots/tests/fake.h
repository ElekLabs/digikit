/* A runtime of a few knobs: the values by (item, track), the settings by key, the kit, the pattern and the arena. The module's knobs are the items 1 to 9 of module 1,
   the device's, when `device` is set, those of module 2, items 20 to 25: track 2 has a knob that comes earlier in the list than the first of track 1. */
#ifndef DK_SNAPSHOTS_FAKE_H
#define DK_SNAPSHOTS_FAKE_H
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <dk/core/status.h>

#include "../src/c/device/calls.h"

#define ITEMS 64
#define MODULE_KNOBS 9u
#define KIT_KNOB 9u /* a knob of the module with one value for the kit */

static struct {
    int16_t values[ITEMS][16];
    int gone[ITEMS];  /* knobs that are not there */
    int busy[ITEMS];  /* knobs whose service is busy */
    int other[ITEMS]; /* a knob that is gone only for its track */
    uint32_t knobs;   /* the knobs of the module in the list: MODULE_KNOBS, or more */
    uint32_t kit;
    uint32_t project;
    int32_t pattern, step, selected;
    int32_t unreadable; /* what a load answers */
    int device;         /* the device has knobs */
    uint32_t sound[16]; /* the mark of each track's sound */
    uint32_t replaced
        [2]; /* the marks of the kit 100 and of every other one: a bit for each replaced track */
    int refuse_take; /* the next take is refused */
    struct {
        char key[8];
        uint8_t bytes[1024];
        uint32_t len;
    } settings[20];
    int32_t refuse;          /* what a save answers */
    int32_t refuse_place;    /* what a save or removal of a snapshot answers */
    int32_t refuse_way_back; /* what a save or removal of a way back answers */
    int full;                /* a full project: no save that takes more room */
    int refuse_in;           /* the save or removal that this counts down to is refused, once */
    int cut_in;              /* the power goes at the save or removal that this counts down to */
    int cut;                 /* it has gone: nothing is written any more */
    int no_memory;
    int blocks; /* blocks of the arena that are not freed */
    int sets;
    int fail_set; /* the next write of a knob is refused */
    int stuck;    /* every write of a knob is refused */
} fake;

static int32_t fake_get(dk_param_id id, uint32_t track, int32_t *value)
{
    if (fake.busy[id.item])
        return DK_E_BUSY;
    if (fake.gone[id.item])
        return DK_E_NOT_FOUND;
    *value = fake.values[id.item][track];
    return 0;
}

static int32_t fake_set(dk_param_id id, uint32_t track, int32_t value)
{
    if (fake.stuck)
        return DK_E_BUSY;
    if (fake.fail_set) {
        fake.fail_set = 0;
        return DK_E_BUSY;
    }
    fake.values[id.item][track] = (int16_t)value;
    fake.sets++;
    return 0;
}

static uint32_t fake_kit(void)
{
    return fake.kit;
}

static uint32_t fake_project(void)
{
    return fake.project;
}

static int find(const char *key)
{
    for (int i = 0; i < 20; i++)
        if (!strcmp(fake.settings[i].key, key))
            return i;
    return -1;
}

static int32_t fake_load(const char *key, void *out, uint32_t cap)
{
    const int at = find(key);
    if (fake.unreadable)
        return fake.unreadable;
    if (at < 0)
        return DK_E_SET_NOKEY;
    if (fake.settings[at].len > cap)
        return DK_E_SET_VALUE;
    memcpy(out, fake.settings[at].bytes, fake.settings[at].len);
    return (int32_t)fake.settings[at].len;
}

static int refused_now(void)
{
    if (fake.cut_in && !--fake.cut_in)
        fake.cut = 1;
    return fake.cut || (fake.refuse_in && !--fake.refuse_in);
}

static int32_t fake_save(const char *key, const void *value, uint32_t len)
{
    if (fake.refuse)
        return fake.refuse;
    if (fake.refuse_place && key[0] == 's')
        return fake.refuse_place;
    if (fake.refuse_way_back && key[0] == 'w')
        return fake.refuse_way_back;
    if (refused_now())
        return DK_E_SET_FULL;
    int at = find(key);
    if (fake.full && (at < 0 || len > fake.settings[at].len))
        return DK_E_SET_FULL;
    if (at < 0)
        at = find("");
    strcpy(fake.settings[at].key, key);
    memcpy(fake.settings[at].bytes, value, len);
    fake.settings[at].len = len;
    return 0;
}

static int32_t fake_remove(const char *key)
{
    const int at = find(key);
    if (at < 0)
        return DK_E_SET_NOKEY;
    if (fake.refuse)
        return fake.refuse;
    if (fake.refuse_place && key[0] == 's')
        return fake.refuse_place;
    if (fake.refuse_way_back && key[0] == 'w')
        return fake.refuse_way_back;
    if (refused_now())
        return DK_E_BUSY;
    memset(&fake.settings[at], 0, sizeof fake.settings[at]);
    return 0;
}

static int32_t fake_next(dk_param_id *p)
{
    const uint32_t last = fake.knobs;
    if (!p->module && !p->item)
        *p = (dk_param_id){1, 1};
    else if (p->item < (p->module == 1 ? last : 25u))
        p->item++;
    else
        return DK_E_NOT_FOUND;
    return 0;
}

static int32_t fake_device_first(uint32_t track, dk_param_id *out)
{
    if (track >= 8)
        return DK_E_RANGE;
    if (!fake.device)
        return DK_E_NOT_FOUND;
    *out = (dk_param_id){2, track == 1 ? 20u : 22u};
    return 0;
}

/* "Knob 7": the label of an item. A knob that is gone is of a module that is not loaded, unless `other` says that only the track lacks it. */
static int32_t fake_info(dk_param_id id, dk_param_info_t *out)
{
    if (fake.gone[id.item] && !fake.other[id.item])
        return DK_E_NOT_FOUND;
    memset(out, 0, sizeof *out);
    snprintf(out->label, sizeof out->label, "Knob %u", (unsigned)id.item);
    out->scope = id.item == KIT_KNOB ? DK_PARAM_SCOPE_KIT : DK_PARAM_SCOPE_TRACK;
    return 0;
}

static void *fake_alloc(uint32_t bytes)
{
    if (fake.no_memory)
        return 0;
    fake.blocks++;
    return malloc(bytes);
}

static void fake_free(void *block)
{
    fake.blocks--;
    free(block);
}

static int32_t fake_selected(void)
{
    return fake.selected;
}

static int32_t fake_sound_mark(uint32_t track, uint32_t *mark)
{
    if (track >= 8)
        return DK_E_RANGE;
    *mark = fake.sound[track];
    return 0;
}

static int32_t fake_replaced(uint32_t kit, uint32_t *tracks)
{
    *tracks = fake.replaced[kit != 100];
    return 0;
}

static int32_t fake_replaced_take(uint32_t kit, uint32_t tracks)
{
    if (fake.refuse_take) {
        fake.refuse_take = 0;
        return DK_E_BUSY;
    }
    fake.replaced[kit != 100] &= ~tracks;
    return 0;
}

static int32_t fake_step(void)
{
    return fake.step;
}

static int32_t fake_pattern(void)
{
    return fake.pattern;
}

static const snapshots_calls fake_calls = {
    .get = fake_get,
    .set = fake_set,
    .kit = fake_kit,
    .project = fake_project,
    .load = fake_load,
    .save = fake_save,
    .remove = fake_remove,
    .next = fake_next,
    .device_first = fake_device_first,
    .info = fake_info,
    .alloc = fake_alloc,
    .free = fake_free,
    .selected_track = fake_selected,
    .sound_mark = fake_sound_mark,
    .replaced = fake_replaced,
    .replaced_take = fake_replaced_take,
    .turn_goes_to_step = fake_step,
    .pattern = fake_pattern,
};

static void fake_reset(void)
{
    memset(&fake, 0, sizeof fake);
    fake.kit = 100;
    fake.project = 7;
    fake.knobs = MODULE_KNOBS;
}

#endif
