/* <dk/platform/actions.h>: what a module offers to input, as const data. Hand-written.

   A module declares its actions in one const table under a standard name, the way it exports `dk_module`:

       static void open_page(void *arg, uint32_t index);
       static void set_density(void *arg, uint32_t index, int32_t value);

       const dk_action_def dk_module_actions[] = {
           { .size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page",
             .kind = DK_ACTION_TRIGGER, .on = open_page },
           { .size = sizeof(dk_action_def), .id = "density", .label = "Density",
             .kind = DK_ACTION_VALUE, .min = 0, .max = 32, .set = set_density },
       };
       const uint32_t dk_module_actions_count = 2;

   `patchkit pack` reads the table from the built module (no code runs) and lists the table and its count as exports of the module (not header data); an input service, such as the shortcuts service, reads the table and the
   callbacks from the loaded module. An action creates no service need: a module with actions and no key bindings needs no input service. How a key triggers an action is
   <dk/platform/key_bindings.h>.

   `id` is lower-case letters, digits, `-` and `_`, unique in the module (at most DK_MODULE_ACTIONS actions); `label` is 1 to 23 printable characters. A trigger has `on` and may have `off`; a value has `min` less than
   `max` and `set`. The callbacks run in the UI task, short, no waiting. `index` is 0 for a single key, 0 to n-1 for a key group, and 0 for a value. `arg` is passed to every callback.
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

enum { DK_ACTION_TRIGGER = 1, DK_ACTION_VALUE = 2 };
_Static_assert(DK_ACTION_TRIGGER == DK_ACTION_KIND_TRIGGER, "action kind trigger");
_Static_assert(DK_ACTION_VALUE == DK_ACTION_KIND_VALUE, "action kind value");

/** Runs a trigger action, on the press or on the release.
    @param arg the `arg` of the action
    @param index 0 for a single key, or the number of the key in its key group */
typedef void dk_action_trigger_fn(void *arg, uint32_t index);
/** Sets the value of a value action.
    @param arg the `arg` of the action
    @param index 0
    @param value the new value, from `min` to `max` */
typedef void dk_action_value_fn(void *arg, uint32_t index, int32_t value);

/** One action that a module offers: what a key binding can trigger or set. */
typedef struct dk_action_def {
    uint32_t size;             /* sizeof(dk_action_def) */
    const char *id;            /* the action's name */
    const char *label;         /* the text a list shows */
    uint32_t kind;             /* DK_ACTION_TRIGGER or DK_ACTION_VALUE */
    int32_t min;               /* a value: the least value */
    int32_t max;               /* a value: the greatest value */
    dk_action_trigger_fn *on;  /* a trigger: runs on the press */
    dk_action_trigger_fn *off; /* a trigger: runs on the release (NULL: none) */
    dk_action_value_fn *set;   /* a value: sets it */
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
_Static_assert(offsetof(dk_action_def, min) == DK_ACTION_DEF_MIN, "dk_action_def.min");
_Static_assert(offsetof(dk_action_def, max) == DK_ACTION_DEF_MAX, "dk_action_def.max");
_Static_assert(offsetof(dk_action_def, on) == DK_ACTION_DEF_ON, "dk_action_def.on");
_Static_assert(offsetof(dk_action_def, off) == DK_ACTION_DEF_OFF, "dk_action_def.off");
_Static_assert(offsetof(dk_action_def, set) == DK_ACTION_DEF_SET, "dk_action_def.set");
_Static_assert(offsetof(dk_action_def, arg) == DK_ACTION_DEF_ARG, "dk_action_def.arg");
_Static_assert(offsetof(dk_action_def, scope) == DK_ACTION_DEF_SCOPE, "dk_action_def.scope");
#endif

/* The standard exported names of a module that has actions. */
extern const dk_action_def dk_module_actions[];
extern const uint32_t dk_module_actions_count;
#endif
