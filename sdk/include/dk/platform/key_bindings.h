/* <dk/platform/key_bindings.h>: the default keys of a module's actions, as const data. Hand-written.

       const dk_key_binding_def dk_module_key_bindings[] = {
           { .size = sizeof(dk_key_binding_def), .action = "mantra",
             .hold = DK_KEY_TRK, .press = DK_KEY_PAGE },
       };
       const uint32_t dk_module_key_bindings_count = 1;

   `action` is the `id` of an action of the same module (<dk/platform/actions.h>); `patchkit pack` refuses a binding that names none. While `hold` is down, a press of `press`
   triggers the action. `hold` is a logical key; `press` is a logical key (<dk/shared/keys.h>) or a key group (`DK_KEYGROUP_TRACK`, the same header), whose keys the device
   decides. The table is device-neutral. A non-empty table gives the module a hard need on the shortcuts service (patchkit writes it): the file loads the service for the module. These are default bindings only: the user's overrides replace keys, never actions. At most DK_MODULE_KEY_BINDINGS bindings. `size` is as for `dk_action_def`. */
#ifndef DK_PLATFORM_KEY_BINDINGS_H
#define DK_PLATFORM_KEY_BINDINGS_H
#include <stddef.h>
#include <stdint.h>
#include <dk/shared/keys.h>
#include <dk/shared/limits.h>

/** One default key binding of an action: hold one key and press another. */
typedef struct dk_key_binding_def {
    uint32_t size;      /* sizeof(dk_key_binding_def) */
    const char *action; /* the id of the action the keys trigger */
    uint16_t hold;      /* the logical key to hold */
    uint16_t press;     /* a logical key or a key group */
} dk_key_binding_def;

/* The layout patchkit reads the table by (`[limits.module_shortcuts]` of sdk/decl, generated into <dk/shared/limits.h> and into `dkrt_sdk::shortcuts`); see <dk/platform/actions.h>. */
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

/* The standard exported names of a module that has key bindings. */
extern const dk_key_binding_def dk_module_key_bindings[];
extern const uint32_t dk_module_key_bindings_count;
#endif
