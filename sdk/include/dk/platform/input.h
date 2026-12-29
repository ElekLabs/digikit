/**
 * @file dk/platform/input.h
 *
 * The input functions press panel keys and turn encoders from software.
 *
 * Use them to control the device as a user does. Call `dk_input_open` in `init`, then call `dk_input_key` or `dk_input_turn` from the UI task (<dk/input/gen/imports.h>).
 * The key codes and the encoder numbers are those of the device, not the `DK_KEY_*` names.
 *
 * Limits: it needs core/input. Without it, `dk_input_open` returns DK_E_MISSING. */
#ifndef DK_INPUT_H
#define DK_INPUT_H
/* For maintainers: the codes and numbers are [input] and [panel] of the device file; the calls go through the firmware's own panel decoders. */
#include <dk/core/module.h>
#endif
