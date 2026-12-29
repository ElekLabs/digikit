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

/** A key combination: the same three values as a shortcut has (`dk_shortcut_entry`). All zero is no keys. */
typedef struct dk_key_chord {
    uint16_t hold;  /**< the key that the user holds, a `DK_KEY_*` value; 0 for none */
    uint16_t press; /**< the first key that the user presses, a `DK_KEY_*` value */
    uint16_t count; /**< the number of keys from `press`: 1, or more for a range; 0 for no keys */
} dk_key_chord;

/** The size of key caps. */
typedef enum dk_key_caps_size {
    DK_KEY_CAPS_SMALL = 0, /**< caps of `DK_KEY_CAPS_SMALL_H` rows, small font */
    DK_KEY_CAPS_LARGE = 1  /**< large font; the box has `DK_KEY_CAPS_LARGE_H` rows */
} dk_key_caps_size;

/**
 * Returns a key combination.
 * @param hold the key to hold, or 0
 * @param press the first key to press
 * @param count the number of keys from `press`
 * @return the combination
 */
static inline dk_key_chord dk_key_chord_make(uint32_t hold, uint32_t press, uint32_t count)
{
    return (dk_key_chord){(uint16_t)hold, (uint16_t)press, (uint16_t)count};
}

/**
 * Returns the width that the caps of `chord` take.
 * @param c a canvas that measures the text
 * @param chord the keys; NULL or a count of 0 gives 0
 * @param device the device number, from `dk_module_ctx_device`
 * @param size the size of the caps
 * @return the width in pixels
 */
int32_t dk_key_caps_width(const dk_canvas *c, const dk_key_chord *chord, uint32_t device,
                          dk_key_caps_size size);

/**
 * Draws the caps of `chord` from the left edge of the box `c`. It does not clear the box.
 * @param c the box; NULL or a canvas without the calls that the caps need draws nothing
 * @param chord the keys; NULL or a count of 0 draws nothing
 * @param device the device number, from `dk_module_ctx_device`
 * @param size the size of the caps
 * @return the width in pixels
 */
int32_t dk_key_caps_draw(const dk_canvas *c, const dk_key_chord *chord, uint32_t device,
                         dk_key_caps_size size);
#endif
