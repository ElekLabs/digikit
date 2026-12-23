/* <dk/platform/bindings.h>: the default bindings of a module's actions, as const data. Hand-written. A binding says that a source controls a target.

       const dk_binding_def dk_module_bindings[] = {
           { .size = sizeof(dk_binding_def), .target = "mantra", .source = DK_SOURCE_KEY,
             .code.key = { .hold = DK_KEY_TRK, .press = DK_KEY_PAGE } },
           { .size = sizeof(dk_binding_def), .target = "density", .source = DK_SOURCE_CC,
             .code.midi = { .number = 20 } },
       };
       const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

   `target` is the `id` of an action of the same module (<dk/platform/actions.h>); `patchkit pack` refuses a binding that names none. `source` is the kind of the controller and `code`
   says which one:
     DK_SOURCE_KEY   `code.key`: while `hold` is down, a press of `press` fires the target. `hold` is a logical key, or 0 for no hold; `press` is a logical key (<dk/shared/keys.h>) or a
                     key group (`DK_KEYGROUP_TRACK`, the same header), whose keys the device decides.
     DK_SOURCE_CC, DK_SOURCE_NRPN, DK_SOURCE_NOTE   `code.midi.number`: the control change (0 to 127), NRPN (0 to 16383) or note (0 to 127) number.
   The table is device-neutral. A key source gives the module a hard need on the shortcuts service (patchkit writes it): the file loads the service for the module. A MIDI source gives no
   need: it waits until a service that reads it is loaded. These are default bindings only: the user's changes replace the source, never the target. At most DK_MODULE_BINDINGS bindings. Write the count with `sizeof` as shown, as for the actions; `patchkit pack` refuses another number.
   `size` is as for `dk_action_def`. It replaces `dk_module_key_bindings`, which `patchkit pack` refuses. */
#ifndef DK_PLATFORM_BINDINGS_H
#define DK_PLATFORM_BINDINGS_H
#include <stddef.h>
#include <stdint.h>
#include <dk/shared/keys.h>
#include <dk/shared/limits.h>

enum { DK_SOURCE_KEY = 1, DK_SOURCE_CC = 2, DK_SOURCE_NRPN = 3, DK_SOURCE_NOTE = 4 };
_Static_assert(DK_SOURCE_KEY == DK_BINDING_SOURCE_KEY, "binding source key");
_Static_assert(DK_SOURCE_CC == DK_BINDING_SOURCE_CC, "binding source cc");
_Static_assert(DK_SOURCE_NRPN == DK_BINDING_SOURCE_NRPN, "binding source nrpn");
_Static_assert(DK_SOURCE_NOTE == DK_BINDING_SOURCE_NOTE, "binding source note");

typedef struct dk_binding_def {
    uint32_t size;      /* sizeof(dk_binding_def) */
    const char *target; /* the id of the action the source controls */
    uint8_t source;     /* DK_SOURCE_* */
    uint8_t reserved[3];
    union {
        struct {
            uint16_t hold;  /* the logical key to hold, 0 for none */
            uint16_t press; /* a logical key or a key group */
        } key;
        struct {
            uint16_t number; /* the CC, NRPN or note number */
            uint16_t unused;
        } midi;
    } code;
} dk_binding_def;

/* The layout patchkit reads the table by (`[limits.module_shortcuts]` of sdk/decl, generated into <dk/shared/limits.h> and into `dkrt_sdk::shortcuts`); see <dk/platform/actions.h>. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_binding_def) == DK_BINDING_DEF_BYTES, "dk_binding_def size");
_Static_assert(offsetof(dk_binding_def, size) == 0, "dk_binding_def.size");
_Static_assert(offsetof(dk_binding_def, target) == DK_BINDING_DEF_TARGET, "dk_binding_def.target");
_Static_assert(offsetof(dk_binding_def, source) == DK_BINDING_DEF_SOURCE, "dk_binding_def.source");
_Static_assert(offsetof(dk_binding_def, code.key.hold) == DK_BINDING_DEF_KEY_HOLD,
               "dk_binding_def.code.key.hold");
_Static_assert(offsetof(dk_binding_def, code.key.press) == DK_BINDING_DEF_KEY_PRESS,
               "dk_binding_def.code.key.press");
_Static_assert(offsetof(dk_binding_def, code.midi.number) == DK_BINDING_DEF_NUMBER,
               "dk_binding_def.code.midi.number");
#endif

/* The standard exported names of a module that has bindings. */
extern const dk_binding_def dk_module_bindings[];
extern const uint32_t dk_module_bindings_count;
#endif
