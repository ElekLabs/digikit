/* device_calls: the calls of calls.h on the device: the parameter directory, the knobs of the device (services/device-knobs) and the module's settings. */
#ifndef DK_SNAPSHOTS_DEVICE_CALLS_H
#define DK_SNAPSHOTS_DEVICE_CALLS_H
#include <dk/core/module.h>

#include "calls.h"

/* In `init`: 0, or why the settings do not open. */
int32_t device_calls_init(dk_module_ctx *ctx);
extern const snapshots_calls device_calls;

#endif
