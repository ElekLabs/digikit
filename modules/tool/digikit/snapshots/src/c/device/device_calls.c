/* device_calls: see device_calls.h. */
#include "device_calls.h"

#include <dk/core/mem.h>
#include <dk/device_knobs/gen/imports.h>
#include <dk/platform/project.h>
#include <dk/platform/settings.h>
#include <dk/shared/imports.h>

static dk_settings *settings;

static uint32_t live_kit(void)
{
    return dk_device_knobs_live_kit();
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

static int of_track(dk_param_id id)
{
    dk_param_info_t info;
    return dk_param_info(id, &info) == 0 && info.scope == DK_PARAM_SCOPE_TRACK;
}

static int32_t turn_goes_to_step(void)
{
    return dk_device_knobs_turn_target();
}

static int32_t sound_mark(uint32_t track, uint32_t *mark)
{
    return dk_device_knobs_sound_mark(track, mark);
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
    .load = load,
    .save = dk_project_setting_put,
    .remove = drop,
    .next = dk_param_next,
    .device_first = device_first,
    .of_track = of_track,
    .alloc = dk_alloc,
    .free = dk_free,
    .selected_track = dk_selected_track,
    .sound_mark = sound_mark,
    .turn_goes_to_step = turn_goes_to_step,
    .pattern = pattern,
};
