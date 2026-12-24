/**
 * @file dk/platform/intro.h
 *
 * A module can replace the boot animation of the firmware with its own.
 *
 * Use `dk_intro_take` (<dk/runtime/gen/imports.h>) in `init`, with a function that returns one picture for each tick, and the number of ticks. There are 30 ticks a second.
 * The animation runs after the boot checks and uses no card access, so read your pictures in `init`.
 *
 * - `frame`: `const uint8_t *frame(uint32_t tick, void *arg)` returns the 1024-byte bitmap of this tick, 128 x 64 pixels in the device's own format, or NULL to end the animation. The last picture stays on the screen.
 *   It runs on the intro task. It must not block and must not call an import. The bitmap must stay valid until the next call.
 * - `done`: `void done(void *arg)`, or NULL. It runs one time in the UI task after the animation. Free your buffers there, not in `frame`.
 * - `ticks`: 1 to 300.
 *
 * Call `dk_intro_take` as the last step of `init`. Then a module that fails to load does not keep the animation.
 * It returns 0 or an error: DK_E_NOT_FOUND (not in `init`), DK_E_CONTRACT (no `frame`, or `ticks` out of range), DK_E_BUSY (another module has it) or DK_E_BOOT_ONLY (the animation is over). After an error, the firmware animation runs.
 *
 * Limits: one module at a time. A fault in `frame` goes to the firmware's fault handler. After several failed boots the device starts in safe mode, where no module loads. */
#ifndef DK_INTRO_H
#define DK_INTRO_H
#include <dk/core/module.h>
#include <dk/core/status.h>

#define DK_INTRO_TICKS_MAX 300u
#define DK_INTRO_BYTES 1024u /**< the size of the bitmap of one tick */

/** Other names for the errors of <dk/core/status.h>. */
#define DK_INTRO_E_NOT_FOUND DK_E_NOT_FOUND /**< not in `init` */
#define DK_INTRO_E_BUSY DK_E_BUSY           /**< another module has the animation */
#define DK_INTRO_E_BOOT_ONLY DK_E_BOOT_ONLY /**< the animation is over */
#define DK_INTRO_E_CONTRACT DK_E_CONTRACT   /**< no `frame`, or `ticks` out of range */

#endif
