/* <dk/platform/actions.h>: what a module offers to input, as const data. Hand-written.

   A module declares its actions in one const table under a standard name, the way it exports `dk_module`:

       static void open_page(void *arg, uint32_t index);

       const dk_action_def dk_module_actions[] = {
           { .size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page",
             .kind = DK_ACTION_TRIGGER, .on = open_page },
       };
       const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

   Write the count in this form, so it cannot differ from the table: `patchkit pack` checks the count times the stride against the size of the table symbol and refuses a module whose count is another number.

   `patchkit pack` reads the table from the built module (no code runs) and lists the table and its count as exports of the module (not header data); an input service, such as the shortcuts service, reads the table and the
   callbacks from the loaded module. An action creates no service need: a module with actions and no key bindings needs no input service. How a key triggers an action is
   <dk/platform/bindings.h>.

   `id` is lower-case letters, digits, `-` and `_`, unique in the module (at most DK_MODULE_ACTIONS actions); `label` is 1 to 23 printable characters. Every action is a trigger: it has `on` and may have `off`. An action has no value: a value is a parameter (docs/plans/extensible-architecture.md 4.4). The three `reserved` fields are 0 or NULL; `patchkit pack` and the loader refuse another value. The callbacks run in the UI task, short, no waiting. `index` is 0 for a single key and 0 to n-1 for a key group. `arg` is passed to every callback.
   `size` is the byte size of the entry and the stride of the array; a later version appends fields and a reader uses what `size` covers: an entry built before `scope` (40 bytes) has none and is global.

   A scoped action: `.scope = page_id` names a page of this module by its view `id`. Declare the id once, as a constant, and use it in both places, so a typo cannot make a shortcut that never fires:
   `static const char page_id[] = "mantra-page";` then `.id = page_id` in the `dk_ui_view_desc` and `.scope = page_id` in the action. Its key bindings fire only for a chord that started while that page was open and on top
   (no stock screen, dialog or overlay over it) and whose focused control has no chord for the press (`dk_ui_view_set_chords` of <dk/platform/ui.h>); a page's binding may take the keys of a global one and wins
   while its page is on top. A modal page lets no page or global binding fire. The scope is decided when the chord starts, at its first key (the hold key): a stock view that the held key itself pushes (TRK, FUNC)
   does not cover the page for the chord, and a page that opens while the key is held does not take it over. Nothing is activated or dropped when the page opens or closes. The page must have an `input` callback. */
#ifndef DK_PLATFORM_ACTIONS_H
#define DK_PLATFORM_ACTIONS_H
#include <stddef.h>
#include <stdint.h>
#include <dk/shared/limits.h>

enum { DK_ACTION_TRIGGER = 1 };
_Static_assert(DK_ACTION_TRIGGER == DK_ACTION_KIND_TRIGGER, "action kind trigger");

typedef void dk_action_trigger_fn(void *arg, uint32_t index);

typedef struct dk_action_def {
    uint32_t size;             /* sizeof(dk_action_def) */
    const char *id;            /* the action's name */
    const char *label;         /* the text a list shows */
    uint32_t kind;             /* DK_ACTION_TRIGGER */
    uint32_t reserved_a;       /* 0 */
    uint32_t reserved_b;       /* 0 */
    dk_action_trigger_fn *on;  /* runs on the press */
    dk_action_trigger_fn *off; /* runs on the release (NULL: none) */
    void *reserved_c;          /* NULL */
    void *arg;                 /* given to every callback (NULL: none) */
    const char *
        scope; /* NULL: a global action; else the `id` of a page this module opens (`dk_ui_view_desc.id`): the action's key bindings fire only while that page is on top. Since runtime 0.20.1 */
} dk_action_def;

/* The layout patchkit reads the table by (`[limits.module_shortcuts]` of sdk/decl: the same numbers, generated into <dk/shared/limits.h> and into `dkrt_sdk::shortcuts`). The ColdFire has 4-byte pointers; a
   host build with wider ones does not check. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_action_def) == DK_ACTION_DEF_BYTES, "dk_action_def size");
_Static_assert(offsetof(dk_action_def, size) == 0, "dk_action_def.size");
_Static_assert(offsetof(dk_action_def, id) == DK_ACTION_DEF_ID, "dk_action_def.id");
_Static_assert(offsetof(dk_action_def, label) == DK_ACTION_DEF_LABEL, "dk_action_def.label");
_Static_assert(offsetof(dk_action_def, kind) == DK_ACTION_DEF_KIND, "dk_action_def.kind");
_Static_assert(offsetof(dk_action_def, reserved_a) == DK_ACTION_DEF_RESERVED_A,
               "dk_action_def.reserved_a");
_Static_assert(offsetof(dk_action_def, reserved_b) == DK_ACTION_DEF_RESERVED_B,
               "dk_action_def.reserved_b");
_Static_assert(offsetof(dk_action_def, on) == DK_ACTION_DEF_ON, "dk_action_def.on");
_Static_assert(offsetof(dk_action_def, off) == DK_ACTION_DEF_OFF, "dk_action_def.off");
_Static_assert(offsetof(dk_action_def, reserved_c) == DK_ACTION_DEF_RESERVED_C,
               "dk_action_def.reserved_c");
_Static_assert(offsetof(dk_action_def, arg) == DK_ACTION_DEF_ARG, "dk_action_def.arg");
_Static_assert(offsetof(dk_action_def, scope) == DK_ACTION_DEF_SCOPE, "dk_action_def.scope");
#endif

/* The standard exported names of a module that has actions. */
extern const dk_action_def dk_module_actions[];
extern const uint32_t dk_module_actions_count;
#endif
