/**
 * @file dk/platform/key_bindings.h
 *
 * A key binding gives an action of your module its default keys.
 *
 * Declare the bindings in one constant table with the names `dk_module_key_bindings` and `dk_module_key_bindings_count`:
 *
 *   const dk_key_binding_def dk_module_key_bindings[] = {
 *       { .size = sizeof(dk_key_binding_def), .action = "mantra",
 *         .hold = DK_KEY_TRK, .press = DK_KEY_PAGE },
 *   };
 *   const uint32_t dk_module_key_bindings_count = 1;
 *
 * While the user holds `hold`, a press of `press` triggers the action (<dk/platform/actions.h>). The user can change the keys, but not the action.
 * A module with bindings needs the shortcuts service. The device loads the service with your module.
 *
 * Limits: a module has at most DK_MODULE_KEY_BINDINGS bindings. */
#ifndef DK_PLATFORM_KEY_BINDINGS_H
#define DK_PLATFORM_KEY_BINDINGS_H
/* For maintainers: `patchkit pack` refuses a binding that names no action and writes the hard need on the shortcuts service. The layout is [limits.module_shortcuts] of sdk/decl. */
#include <stddef.h>
#include <stdint.h>
#include <dk/shared/keys.h>
#include <dk/shared/limits.h>

/** One default key binding of an action. */
typedef struct dk_key_binding_def {
    uint32_t size;      /**< `sizeof(dk_key_binding_def)` */
    const char *action; /**< the `id` of an action of the same module */
    uint16_t hold;      /**< the key to hold, a `DK_KEY_*` value of <dk/shared/keys.h> */
    uint16_t
        press; /**< the key to press, or a key group such as DK_KEYGROUP_TRACK; the device says which keys are in a group */
} dk_key_binding_def;

/* The layout of the struct is fixed: the module packer reads the table. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_key_binding_def) == DK_KEY_BINDING_DEF_BYTES, "dk_key_binding_def size");
_Static_assert(offsetof(dk_key_binding_def, size) == 0, "dk_key_binding_def.size");
_Static_assert(offsetof(dk_key_binding_def, action) == DK_KEY_BINDING_DEF_ACTION,
               "dk_key_binding_def.action");
_Static_assert(offsetof(dk_key_binding_def, hold) == DK_KEY_BINDING_DEF_HOLD,
               "dk_key_binding_def.hold");
_Static_assert(offsetof(dk_key_binding_def, press) == DK_KEY_BINDING_DEF_PRESS,
               "dk_key_binding_def.press");
#endif

/** The names that a module with key bindings defines. */
extern const dk_key_binding_def dk_module_key_bindings[];
extern const uint32_t dk_module_key_bindings_count;
#endif
