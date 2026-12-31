/* device_calls: see device_calls.h. */
#include "device_calls.h"

#include <dk/device_knobs/gen/imports.h>
#include <dk/platform/project.h>
#include <dk/platform/settings.h>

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

int32_t device_calls_init(dk_module_ctx *ctx)
{
    return dk_settings_open(ctx, &settings);
}

const snapshots_calls device_calls = {
    dk_param_get, dk_param_set, live_kit, load, dk_project_setting_put, drop,
};
