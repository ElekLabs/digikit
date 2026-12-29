/**
 * @file dk/ui/components/key_caps.h
 * Key caps show a key combination as the keys of the panel, for example FUNC + UP.
 *
 * Use them where a screen tells the user which keys to press. Give `dk_key_caps_draw` the box, the keys and the device.
 * Small caps go in a row of a list. Large caps are for a screen where the keys are the subject.
 *
 * Limits: the caps show at most two keys: one to hold and one to press. The press can be a range, such as TRIG 1-16.
 */
#ifndef DK_UI_COMPONENTS_KEY_CAPS_H
#define DK_UI_COMPONENTS_KEY_CAPS_H
/* For maintainers: the draw is runtime/apps/ui-components/src/key_caps.c, compiled into whoever uses it. The names are those of <dk/core/key_names.h>. */
#include <dk/platform/canvas.h>
#include <dk/core/key_names.h>
#include <dk/ui/metrics/key_caps.h>

/** The size of key caps. */
typedef enum dk_key_caps_size {
    DK_KEY_CAPS_SMALL = 0, /**< caps of `DK_KEY_CAPS_SMALL_H` rows, small font */
    DK_KEY_CAPS_LARGE = 1  /**< large font; the box has `DK_KEY_CAPS_LARGE_H` rows */
} dk_key_caps_size;

/**
 * Returns the width that the caps of `keys` take.
 * @param c a canvas that measures the text
 * @param keys the keys; NULL or a count of 0 gives 0
 * @param device the device number, from `dk_module_ctx_device`
 * @param size the size of the caps
 * @return the width in pixels
 */
int32_t dk_key_caps_width(const dk_canvas *c, const dk_key_combo *keys, uint32_t device,
                          dk_key_caps_size size);

/**
 * Draws the caps of `keys` from the left edge of the box `c`. It does not clear the box.
 * @param c the box; NULL or a canvas without the calls that the caps need draws nothing
 * @param keys the keys; NULL or a count of 0 draws nothing
 * @param device the device number, from `dk_module_ctx_device`
 * @param size the size of the caps
 * @return the width in pixels
 */
int32_t dk_key_caps_draw(const dk_canvas *c, const dk_key_combo *keys, uint32_t device,
                         dk_key_caps_size size);
#endif
