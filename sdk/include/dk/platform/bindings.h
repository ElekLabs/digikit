/**
 * @file dk/platform/bindings.h
 *
 * A binding says which source controls an action of your module, such as a key combination.
 *
 * Declare your bindings in one constant table with the names `dk_module_bindings` and `dk_module_bindings_count`:
 *
 *   const dk_binding_def dk_module_bindings[] = {
 *       { .size = sizeof(dk_binding_def), .target = "mantra", .source = DK_SOURCE_KEY,
 *         .code.key = { .hold = DK_KEY_TRK, .press = DK_KEY_PAGE } },
 *       { .size = sizeof(dk_binding_def), .target = "density", .source = DK_SOURCE_CC,
 *         .code.midi = { .number = 20 } },
 *   };
 *   const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];
 *
 * Write the count with `sizeof`, as shown. The module packer refuses a count that does not agree with the table.
 *
 * These are default bindings. The user can change the source, but not the action (<dk/platform/actions.h>).
 * A module with a key binding needs the shortcuts service. The device loads the service with your module.
 * A MIDI binding needs no service. It does nothing until a service that reads MIDI is loaded.
 *
 * The calls `dk_bindings_rebind`, `dk_bindings_reset` and `dk_bindings_stores` change the keys that the user saved. To list the actions and their keys, see
 * <dk/platform/shortcuts.h>. A call that does not save gives one of these:
 *
 * - DK_E_SET_NO_PROJECT: there is no project to keep the change.
 * - DK_E_SET_FULL: the settings have no room for it.
 * - DK_E_NOT_FOUND: no loaded module has this action.
 * - DK_E_RUNTIME: a newer digikit saved the value, and it stays.
 * - DK_E_TABLE_FULL: the loaded modules would have more keys than the shortcuts keep.
 * - DK_E_SET_OFF: the settings store did not take it (no card, or a fault).
 * - DK_E_SET_PARTIAL: all projects have the new keys, but this project keeps its own.
 * - DK_E_SET_SCOPE, DK_E_RANGE, DK_E_CONTRACT: a wrong scope, a NULL `source`, or keys that are not a hold key and a press key or key group.
 * - DK_E_CONTEXT: not the UI task.
 *
 * Limits: a module has at most DK_MODULE_BINDINGS bindings. */
#ifndef DK_PLATFORM_BINDINGS_H
#define DK_PLATFORM_BINDINGS_H
/* For maintainers: `patchkit pack` refuses a binding that names no action, writes the hard need on the shortcuts service for a key source, and refuses `dk_module_key_bindings`, which this table replaced.
   The layout is [limits.module_shortcuts] of sdk/decl. */
#include <stddef.h>
#include <stdint.h>
#include <dk/core/status.h>
#include <dk/shared/imports.h>
#include <dk/shared/keys.h>
#include <dk/shared/limits.h>

/** The stores: the `scope` of dk_bindings_rebind, and the bits of its result and of dk_bindings_stores. */
#define DK_BINDINGS_PROJECT 1u /**< the current project */
#define DK_BINDINGS_DEVICE 2u  /**< the device, for all projects */

/** The kinds of source. */
enum {
    DK_SOURCE_KEY = 1,  /**< a key combination: `code.key` */
    DK_SOURCE_CC = 2,   /**< a MIDI control change, 0 to 127: `code.midi` */
    DK_SOURCE_NRPN = 3, /**< a MIDI NRPN, 0 to 16383: `code.midi` */
    DK_SOURCE_NOTE = 4  /**< a MIDI note, 0 to 127: `code.midi` */
};
_Static_assert(DK_SOURCE_KEY == DK_BINDING_SOURCE_KEY, "binding source key");
_Static_assert(DK_SOURCE_CC == DK_BINDING_SOURCE_CC, "binding source cc");
_Static_assert(DK_SOURCE_NRPN == DK_BINDING_SOURCE_NRPN, "binding source nrpn");
_Static_assert(DK_SOURCE_NOTE == DK_BINDING_SOURCE_NOTE, "binding source note");

/** The code of a key source: a key to hold and a key to press. */
typedef struct dk_binding_key {
    uint16_t
        hold; /**< the key to hold, a `DK_KEY_*` value of <dk/shared/keys.h>, or 0 for no key */
    uint16_t
        press; /**< the key to press, or a key group such as DK_KEYGROUP_TRACK; the device says which keys are in a group */
} dk_binding_key;

/** The code of a MIDI source. */
typedef struct dk_binding_midi {
    uint16_t number; /**< the CC, NRPN or note number */
    uint16_t unused; /**< 0 */
} dk_binding_midi;

/** The code of a source. The kind of the source says which member applies. */
typedef union dk_binding_code {
    dk_binding_key key;   /**< a key source */
    dk_binding_midi midi; /**< a MIDI source */
} dk_binding_code;

/** One default binding of an action. */
typedef struct dk_binding_def {
    uint32_t size;        /**< `sizeof(dk_binding_def)` */
    const char *target;   /**< the `id` of an action of the same module */
    uint8_t source;       /**< a `DK_SOURCE_*` value */
    uint8_t reserved[3];  /**< 0 */
    dk_binding_code code; /**< the source code, as `source` says */
} dk_binding_def;

/* The layout of the struct is fixed: the module packer reads the table. The check runs only on the device build. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_binding_def) == DK_BINDING_DEF_BYTES, "dk_binding_def size");
_Static_assert(offsetof(dk_binding_def, size) == 0, "dk_binding_def.size");
_Static_assert(offsetof(dk_binding_def, target) == DK_BINDING_DEF_TARGET, "dk_binding_def.target");
_Static_assert(offsetof(dk_binding_def, source) == DK_BINDING_DEF_SOURCE, "dk_binding_def.source");
_Static_assert(offsetof(dk_binding_def, code) + offsetof(dk_binding_key, hold) ==
                   DK_BINDING_DEF_KEY_HOLD,
               "dk_binding_def.code.key.hold");
_Static_assert(offsetof(dk_binding_def, code) + offsetof(dk_binding_key, press) ==
                   DK_BINDING_DEF_KEY_PRESS,
               "dk_binding_def.code.key.press");
_Static_assert(offsetof(dk_binding_def, code) + offsetof(dk_binding_midi, number) ==
                   DK_BINDING_DEF_NUMBER,
               "dk_binding_def.code.midi.number");
#endif

/** The names that a module with bindings defines. */
extern const dk_binding_def dk_module_bindings[];
extern const uint32_t dk_module_bindings_count;
#endif
