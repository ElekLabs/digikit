/**
 * @file dk/platform/shortcuts.h
 *
 * These calls show the user's shortcuts: the actions of the loaded modules, the keys of each one, and the capture of new keys.
 *
 * Use them in a module that changes shortcuts. The calls are `dk_shortcuts_list`, `dk_shortcuts_revision`, `dk_shortcuts_capture`, `dk_shortcuts_capture_result`,
 * `dk_shortcuts_capture_cancel` and `dk_shortcuts_check` (<dk/shortcuts/gen/imports.h>). They run in the UI task. To save new keys, use `dk_bindings_rebind` (<dk/platform/bindings.h>).
 *
 *   dk_shortcut_entry e[DK_MAX_SHORTCUT_ACTIONS];
 *   e[0].size = sizeof e[0];                                   // set it before each call
 *   int32_t n = dk_shortcuts_list(0, e, DK_MAX_SHORTCUT_ACTIONS);
 *
 *   dk_shortcuts_capture(e[0].module, e[0].action);            // the next keys are for this action
 *   dk_shortcut_capture c = {.size = sizeof c};                // in a later pass
 *   if (dk_shortcuts_capture_result(&c) == 0 && c.phase == DK_SHORTCUT_CAPTURE_DONE) {
 *       dk_shortcuts_capture_cancel();
 *       dk_bindings_rebind(e[0].module, e[0].action, DK_BINDINGS_DEVICE, c.source);
 *   }
 *
 * The list changes when a module comes or goes and when the user changes keys. Read it again when `dk_shortcuts_revision` gives a new number.
 * Only the module that started a capture reads it or ends it. A capture also ends when its page is not on top any more.
 *
 * A **mode** is for keys that count only for a time, such as YES and NO while your module edits something on the firmware's page. Give `dk_shortcuts_mode_begin` a
 * constant table of keys and calls, and end it with `dk_shortcuts_mode_end`. The keys of a mode are not actions: no list shows them and nothing else operates them.
 * While the mode is on and the firmware's main page is on top, each key of the table goes to your module only, at the press and at the release. All other keys do
 * what they always do. A key of the mode that is the hold key of a key combination still is one: with YES in the mode, YES + TRIG still operates its action. One mode
 * is on at a time.
 *
 * Limits: a module that makes these calls needs the `shortcuts` service. */
#ifndef DK_PLATFORM_SHORTCUTS_H
#define DK_PLATFORM_SHORTCUTS_H

#include <dk/core/key_names.h>
#include <dk/core/status.h>
#include <dk/shared/imports.h>
#include <dk/shared/limits.h>
#include <stddef.h>
#include <stdint.h>

/* For maintainers: the layouts are explicit (padding is a field) and the service checks the same sizes. */

/** The most keys of one mode. */
#define DK_SHORTCUT_MODE_KEYS 8

/** One key of a mode (`dk_shortcuts_mode_begin`). */
typedef struct dk_mode_key {
    uint32_t size; /**< `sizeof(dk_mode_key)` */
    uint32_t key;  /**< a `DK_KEY_*` value */
    void (*on)(
        void *arg,
        uint32_t
            index); /**< runs at the press, or NULL; `index` is the place of the key in the table */
    void (*off)(void *arg, uint32_t index); /**< runs at the release, or NULL */
} dk_mode_key;
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_mode_key) == 16, "dk_mode_key layout");
#endif

/** The bits of dk_shortcut_entry.marks. */
#define DK_SHORTCUT_CLASH                                                                          \
    1u /**< a different action has these keys, so the keys do not operate this one */
#define DK_SHORTCUT_INACTIVE 2u /**< this device does not have one of the keys */
#define DK_SHORTCUT_NO_ROOM                                                                        \
    4u /**< the shortcuts service has no room for these keys, so they do nothing */
#define DK_SHORTCUT_PAGE_ONLY 8u /**< the action operates only on its page */
#define DK_SHORTCUT_CHANGED 16u  /**< the user chose these keys */
#define DK_SHORTCUT_STOCK 32u    /**< the device also uses these keys */
#define DK_SHORTCUT_GROUP 64u    /**< the action takes a key group, not one key */
#define DK_SHORTCUT_NO_GROUP                                                                       \
    128u /**< this device does not have the key group of the action, so keys cannot be set */

/** The number of bytes of a module name, with its NUL. */
#define DK_SHORTCUT_MODULE_BYTES 32

/** One action of a loaded module. */
typedef struct dk_shortcut_entry {
    uint32_t size;   /**< `sizeof(dk_shortcut_entry)`. Set it in the first entry of the array */
    uint32_t module; /**< names the module in the other calls */
    uint32_t action; /**< names the action in the other calls */
    uint16_t hold;   /**< the key that the user holds, a `DK_KEY_*` value; 0 when no keys are set */
    uint16_t press;  /**< the first key that the user presses, a `DK_KEY_*` value */
    uint8_t
        press_count; /**< the number of keys from `press` that operate the action: 1, or more for a key group; 0 when no keys are set */
    uint8_t marks;   /**< DK_SHORTCUT_* bits */
    uint8_t pad[2];  /**< padding */
    char label[DK_ACTION_LABEL_BYTES]; /**< the label of the action, ended by NUL */
    char module_name
        [DK_SHORTCUT_MODULE_BYTES]; /**< the name of the module, or its `<author>/<name>` id when its file has none, ended by NUL */
} dk_shortcut_entry;

/**
 * Returns the keys of an entry as a key combination, for example for key caps.
 * @param entry an entry of the list of shortcuts; not NULL
 * @return the combination
 */
static inline dk_key_combo dk_key_combo_of_shortcut(const dk_shortcut_entry *entry)
{
    return (dk_key_combo){entry->hold, entry->press, entry->press_count};
}
_Static_assert(sizeof(dk_shortcut_entry) == 76, "dk_shortcut_entry layout");
_Static_assert(offsetof(dk_shortcut_entry, label) == 20, "dk_shortcut_entry.label");
_Static_assert(offsetof(dk_shortcut_entry, module_name) == 44, "dk_shortcut_entry.module_name");

/** The values of dk_shortcut_capture.phase. */
#define DK_SHORTCUT_CAPTURE_IDLE 0u      /**< no capture */
#define DK_SHORTCUT_CAPTURE_WAITING 1u   /**< the next keys that the user presses are taken */
#define DK_SHORTCUT_CAPTURE_DONE 2u      /**< the keys are in the struct */
#define DK_SHORTCUT_CAPTURE_CANCELLED 3u /**< the user pressed NO */

/** The bits of dk_shortcut_capture.flags. */
#define DK_SHORTCUT_CAPTURE_INACTIVE 1u /**< this device does not have one of the keys */
#define DK_SHORTCUT_CAPTURE_CLASH 2u    /**< a different action has these keys */
#define DK_SHORTCUT_CAPTURE_STOCK                                                                  \
    4u /**< the device also uses these keys: `stock_name` says for what */

/** Where a capture is, and the keys that it took. */
typedef struct dk_shortcut_capture {
    uint32_t size; /**< `sizeof(dk_shortcut_capture)`. Set it before the call */
    uint8_t phase; /**< a DK_SHORTCUT_CAPTURE_* value */
    uint8_t
        flags; /**< DK_SHORTCUT_CAPTURE_* bits. The keys, `flags`, `source` and `stock_name` are 0 before DK_SHORTCUT_CAPTURE_DONE */
    uint8_t press_count; /**< as in dk_shortcut_entry */
    uint8_t pad;         /**< padding */
    uint16_t hold;       /**< as in dk_shortcut_entry */
    uint16_t press;      /**< as in dk_shortcut_entry */
    uint8_t source[4];   /**< the keys in the form that `dk_bindings_rebind` takes */
    char stock_name
        [16]; /**< what the device does with these keys, ended by NUL; empty when it does nothing */
} dk_shortcut_capture;
_Static_assert(sizeof(dk_shortcut_capture) == 32, "dk_shortcut_capture layout");
_Static_assert(offsetof(dk_shortcut_capture, hold) == 8, "dk_shortcut_capture.hold");
_Static_assert(offsetof(dk_shortcut_capture, stock_name) == 16, "dk_shortcut_capture.stock_name");

/** A bit of dk_shortcut_check.flags: the hold key is also a press key. */
#define DK_SHORTCUT_CHECK_SAME_KEY 8u

/** What keys are for an action, from `dk_shortcuts_check`. */
typedef struct dk_shortcut_check {
    uint32_t size; /**< `sizeof(dk_shortcut_check)`. Set it before the call */
    uint8_t
        flags; /**< DK_SHORTCUT_CAPTURE_INACTIVE, DK_SHORTCUT_CAPTURE_CLASH, DK_SHORTCUT_CAPTURE_STOCK and DK_SHORTCUT_CHECK_SAME_KEY bits */
    uint8_t
        press_count; /**< the number of keys that `press` stands for: 1, or more for a key group */
    uint16_t press;  /**< the first of these keys, a `DK_KEY_*` value */
    uint32_t clash_module; /**< `module` of the action that has the keys, or 0 */
    uint32_t clash_action; /**< `action` of that action, or 0 */
    uint8_t source[4];     /**< the keys in the form that `dk_bindings_rebind` takes */
    char stock_name
        [16]; /**< what the device does with these keys, ended by NUL; empty when it does nothing */
} dk_shortcut_check;
_Static_assert(sizeof(dk_shortcut_check) == 36, "dk_shortcut_check layout");
_Static_assert(offsetof(dk_shortcut_check, source) == 16, "dk_shortcut_check.source");

#endif
