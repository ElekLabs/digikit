/**
 * @file dk/core/key_names.h
 *
 * The name of each key as the user reads it on a device, and a key combination. All texts about keys use this one table.
 */
#ifndef DK_CORE_KEY_NAMES_H
#define DK_CORE_KEY_NAMES_H
/* For maintainers: hand-written. Where a device prints another name, dk_key_label (generated from devices/<device>.toml) has it. The table is in runtime/apps/ui-components/src/key_names.c,
   linked into each module that calls it (sdk/src/ui). */
#include <dk/shared/key_labels.h>
#include <dk/shared/keys.h>
#include <stdint.h>

/** A key combination as a person reads it: the three key values of a `dk_shortcut_entry` (`dk_key_combo_of_shortcut` of <dk/platform/shortcuts.h>). All zero is no keys. */
typedef struct dk_key_combo {
    uint16_t hold;  /**< the key that the user holds, a `DK_KEY_*` value; 0 for none */
    uint16_t press; /**< the first key that the user presses, a `DK_KEY_*` value */
    uint16_t
        press_count; /**< the number of keys from `press`: 1, or more for a range; 0 for no keys */
} dk_key_combo;

/** The longest text of `dk_key_names_press` and its NUL. */
enum { DK_KEY_NAMES_PRESS_BYTES = 24 };

/**
 * Returns the name of a key on a device.
 * @param device the device number, from `dk_module_ctx_device`
 * @param key a `DK_KEY_*` value
 * @return the name; "" for `DK_KEY_NONE`; "?" for a value that is no key
 */
const char *dk_key_name(uint32_t device, uint32_t key);

/**
 * Writes the text of the keys that the user presses: one name, or a range such as TRIG 1-16.
 * @param out receives the text and its NUL, `DK_KEY_NAMES_PRESS_BYTES` bytes
 * @param device the device number, from `dk_module_ctx_device`
 * @param press the first key, a `DK_KEY_*` value
 * @param count the number of consecutive keys from `press`; 0 writes an empty text
 * @return the number of characters
 */
uint32_t dk_key_names_press(char out[DK_KEY_NAMES_PRESS_BYTES], uint32_t device, uint32_t press,
                            uint32_t count);

#endif
