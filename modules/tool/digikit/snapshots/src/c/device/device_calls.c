/* device_calls: see device_calls.h. */
#include "device_calls.h"

#include <dk/core/mem.h>
#include <dk/device_knobs/gen/imports.h>
#include <dk/platform/project.h>
#include <dk/project/gen/imports.h>
#include <dk/platform/settings.h>
#include <dk/shared/imports.h>

static dk_settings *settings;

static uint32_t live_kit(void)
{
    return dk_device_knobs_live_kit();
}

/* FNV-1a of the slot and the name of the current project. */
static uint32_t project(void)
{
    uint32_t slot;
    uint8_t name[16];
    if (dk_project_current(&slot, name) != 0)
        return 0;
    uint32_t n = (2166136261u ^ slot) * 16777619u;
    for (uint32_t i = 0; i < sizeof name; i++)
        n = (n ^ name[i]) * 16777619u;
    return n ? n : 1u;
}

static int32_t load(const char *key, void *out, uint32_t cap)
{
    return dk_settings_get(settings, key, out, cap);
}

static int32_t drop(const char *key)
{
    return dk_settings_remove(settings, key);
}

static int32_t device_first(uint32_t track, dk_param_id *out)
{
    return dk_device_knobs_first(track, out);
}

static int32_t turn_goes_to_step(void)
{
    return dk_device_knobs_turn_target();
}

static int32_t sound_mark(uint32_t track, uint32_t *mark)
{
    return dk_device_knobs_sound_mark(track, mark);
}

static int32_t replaced(uint32_t kit, uint32_t *tracks)
{
    return dk_device_knobs_replaced(kit, tracks);
}

static int32_t replaced_take(uint32_t kit, uint32_t tracks)
{
    return dk_device_knobs_replaced_take(kit, tracks);
}

static int32_t pattern(void)
{
    return dk_device_knobs_live_pattern();
}

int32_t device_calls_init(dk_module_ctx *ctx)
{
    return dk_settings_open(ctx, &settings);
}

const snapshots_calls device_calls = {
    .get = dk_param_get,
    .set = dk_param_set,
    .kit = live_kit,
    .project = project,
    .load = load,
    .save = dk_project_setting_put,
    .remove = drop,
    .next = dk_param_next,
    .device_first = device_first,
    .info = dk_param_info,
    .alloc = dk_alloc,
    .free = dk_free,
    .selected_track = dk_selected_track,
    .sound_mark = sound_mark,
    .replaced = replaced,
    .replaced_take = replaced_take,
    .turn_goes_to_step = turn_goes_to_step,
    .pattern = pattern,
};
