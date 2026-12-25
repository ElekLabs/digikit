/**
 * @file dk/platform/settings.h
 *
 * The settings keep the values of your module on the card, so they stay after a restart.
 *
 * Use them for small values, such as options. Call `dk_settings_open` in `init`, then `dk_settings_get`, `dk_settings_put` and `dk_settings_remove` (<dk/runtime/gen/imports.h>).
 *
 *   dk_settings_open(ctx, &settings);
 *   n = dk_settings_get(settings, "volume", &v, 1);     // the length, or DK_E_SET_NOKEY when nothing is saved
 *   dk_settings_put(settings, "volume", &v, 1);         // in the UI task
 *
 * The runtime stores a key with the name of your module in front, so each module has its own keys.
 * A key is not empty and does not contain "/" or "..". It has only printable ASCII characters without spaces. The module name, "/" and the key together have at most 47 characters.
 *
 * You define the format of your values. Put a version byte first, and then read old values or reset them.
 * The runtime writes to the card about 2 s after the last change, and before a restart.
 *
 * Call `dk_settings_get` in `init` or in the UI task. Call `dk_settings_put` and `dk_settings_remove` only in the UI task, never from a host command handler or an interrupt. The runtime does not check this.
 *
 * Limits: a value has at most 1024 bytes. All modules and the runtime share 8 KiB. */
#ifndef DK_SETTINGS_H
#define DK_SETTINGS_H
#include <dk/core/module.h>
#include <dk/core/status.h>

/** Other names for the settings errors of <dk/core/status.h>. */
#define DK_SET_E_KEY DK_E_SET_KEY     /**< old handle, or a key that is not allowed */
#define DK_SET_E_FULL DK_E_SET_FULL   /**< the settings store is full */
#define DK_SET_E_NOKEY DK_E_SET_NOKEY /**< the key has no value */
#define DK_SET_E_VALUE DK_E_SET_VALUE /**< a value over 1024 bytes, or a buffer that is too small */
#define DK_SET_E_OFF DK_E_SET_OFF     /**< the settings store is off on this card */

#endif
