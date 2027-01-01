/**
 * @file dk/platform/actions.h
 *
 * An action is something that a key can trigger in your module, such as to open a page.
 *
 * Declare your actions in one constant table with the names `dk_module_actions` and `dk_module_actions_count`:
 *
 *   static void open_page(void *arg, uint32_t index);
 *
 *   const dk_action_def dk_module_actions[] = {
 *       { .size = sizeof(dk_action_def), .id = "mantra", .label = "Mantra page",
 *         .kind = DK_ACTION_TRIGGER, .on = open_page },
 *   };
 *   const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];
 *
 * Write the count with `sizeof`, as shown. The module packer refuses a count that does not agree with the table.
 *
 * The keys of an action are in <dk/platform/bindings.h>. A module with actions but no key bindings needs no other module.
 * Each action is a trigger. A value is a parameter, not an action.
 * For a set of the same thing, such as sixteen slots, declare one numbered action: set `count`. One key binding on a key group operates all the numbers, and a
 * number that is not there is refused.
 * The callbacks run in the UI task. They must be short and must not wait.
 *
 * A page action: set `scope` to the `id` of a view of your module (`dk_ui_view_desc.id`). Use one constant for both, so that the names always agree.
 * Its key bindings work only when that page is open and on top at the first key of the combination. A page binding can use the same keys as a global one, and it wins on its page.
 * They do not work when the focused control of the page uses the key (`dk_ui_view_set_chords`, <dk/platform/ui.h>), or when a window is over the page. The page must have an `input` function.
 *
 * Limits: a module has at most DK_MODULE_ACTIONS actions. */
#ifndef DK_PLATFORM_ACTIONS_H
#define DK_PLATFORM_ACTIONS_H
/* For maintainers: `patchkit pack` reads the table from the built module (no code runs) and lists the table and its count as exports, not header data; an input service (shortcuts) reads them from the loaded module.
   The scope is decided at the chord's first key (the hold key): a stock view that the held key pushes (TRK, FUNC) does not cover the page for the chord, and a page opened while the key is held does not take it over.
   A modal page lets no page or global binding fire. An entry without `scope` is 40 bytes (V1) and global. */
#include <stddef.h>
#include <stdint.h>
#include <dk/shared/limits.h>

enum { DK_ACTION_TRIGGER = 1 };
_Static_assert(DK_ACTION_TRIGGER == DK_ACTION_KIND_TRIGGER, "action kind trigger");

/** Runs a trigger action, at the press or at the release.
    @param arg the `arg` of the action
    @param index 0 for one key, or the position of the key in its key group, from 0. For a numbered action, the number */
typedef void dk_action_trigger_fn(void *arg, uint32_t index);

/** One action of a module. */
typedef struct dk_action_def {
    uint32_t size; /**< `sizeof(dk_action_def)` */
    const char *
        id; /**< the name: lower-case letters, digits, "-" and "_", different for each action of the module */
    const char *label; /**< the text that a list shows, 1 to 23 printable characters */
    uint32_t kind;     /**< DK_ACTION_TRIGGER */
    uint32_t
        count; /**< 0 or 1: a plain action. n: the action has the numbers 0 to n - 1, and `index` is the number. A key group of the action has at most n keys. Since runtime 0.21.10 */
    uint32_t reserved_b;       /**< 0 */
    dk_action_trigger_fn *on;  /**< runs at the press */
    dk_action_trigger_fn *off; /**< runs at the release, or NULL */
    void *reserved_c;          /**< NULL */
    void *arg;                 /**< given to each callback, or NULL */
    const char *
        scope; /**< NULL for a global action, or the `id` of a page of your module. Since runtime 0.20.1 */
} dk_action_def;

/* The layout of the struct is fixed: the module packer reads the table. The check runs only on the device build. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_action_def) == DK_ACTION_DEF_BYTES, "dk_action_def size");
_Static_assert(offsetof(dk_action_def, size) == 0, "dk_action_def.size");
_Static_assert(offsetof(dk_action_def, id) == DK_ACTION_DEF_ID, "dk_action_def.id");
_Static_assert(offsetof(dk_action_def, label) == DK_ACTION_DEF_LABEL, "dk_action_def.label");
_Static_assert(offsetof(dk_action_def, kind) == DK_ACTION_DEF_KIND, "dk_action_def.kind");
_Static_assert(offsetof(dk_action_def, count) == DK_ACTION_DEF_COUNT, "dk_action_def.count");
_Static_assert(offsetof(dk_action_def, reserved_b) == DK_ACTION_DEF_RESERVED_B,
               "dk_action_def.reserved_b");
_Static_assert(offsetof(dk_action_def, on) == DK_ACTION_DEF_ON, "dk_action_def.on");
_Static_assert(offsetof(dk_action_def, off) == DK_ACTION_DEF_OFF, "dk_action_def.off");
_Static_assert(offsetof(dk_action_def, reserved_c) == DK_ACTION_DEF_RESERVED_C,
               "dk_action_def.reserved_c");
_Static_assert(offsetof(dk_action_def, arg) == DK_ACTION_DEF_ARG, "dk_action_def.arg");
_Static_assert(offsetof(dk_action_def, scope) == DK_ACTION_DEF_SCOPE, "dk_action_def.scope");
#endif

/** The names that a module with actions defines. */
extern const dk_action_def dk_module_actions[];
extern const uint32_t dk_module_actions_count;
#endif
