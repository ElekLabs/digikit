/* <dk/platform/shortcuts.h>: key bindings of a module's actions (dk_shortcuts_open, dk_shortcuts_bind). Hand-written.

   A module owns an action: an id, a label and the callbacks. The shortcuts service owns the binding: which keys trigger it. The module declares each action in module.toml:

       [[shortcut]]
       action = "solo"
       label = "Solo track"
       default = { hold = "NO", press = "group:track" }

   `patchkit gen` checks the declaration and writes one constant per action to build/gen/module_ids.h, `DK_SHORTCUT_<ACTION>`, a `dk_shortcut_def` with the keys on each device
   the module's ports name (a group can have 16 keys on one device and 12 on another). The service binds the entry of the device it runs on; a device with no entry gets no
   binding (the call still returns 0 and the module loads, as for a key the device lacks). In `init` the module opens the
   service and binds the callbacks of each action:

       dk_shortcuts *sc;
       dk_shortcuts_open(ctx, &sc);
       dk_shortcuts_bind(sc, &DK_SHORTCUT_SOLO, on, off, arg);

   The binding's press is a range of logical keys (a key group such as the 16 track keys, or one key). While the hold key is down, pressing a key of the range calls `on(arg, index)`
   with the key's place in the range (0 for one key, 0 to n-1 for a group) and the press is not passed to the stock views, so a combination such as [NO]+[TRIG 3] does not also select
   a track. Each further press of a key of the range while the hold key stays down calls `on` again, after the `off` of the earlier press. `off(arg, index)` runs when the pressed key
   or the hold key is released. The hold key is never taken (the stock firmware needs it), and every other key passes.

   Keys are logical (<dk/gen/keys.h>); a module holds no panel code. A key the device lacks makes the binding inactive, so a module need not check the device. The bindings go away with
   the module. The first module to bind keys that clash (the same hold key, a shared press key) keeps the binding: a later module loads with its binding disabled (the runtime logs
   SHORTCUT_CLASH).

   `on` and `off` run in the UI task, in the key-dispatch of the stock firmware: short, no waiting. A module that draws while the combination is held opens its view in `on` and closes
   it in `off`. */
#ifndef DK_PLATFORM_SHORTCUTS_H
#define DK_PLATFORM_SHORTCUTS_H
#include <dk/core/module.h>
#include <dk/gen/keys.h>

typedef struct dk_shortcut_def dk_shortcut_def; /* also declared by <dk/gen/imports.h> */
/* The default keys of an action on one device. */
typedef struct dk_shortcut_keys {
    uint32_t device; /* the id the runtime reports for the device (0: an unused entry) */
    dk_key hold;     /* the key to hold */
    dk_key press;    /* the first key of the press range */
    uint32_t count; /* the keys of the range: 1 for a single key, a group, such as the track keys */
} dk_shortcut_keys;

enum { DK_SHORTCUT_DEVICES = 4 }; /* the entries of one constant */

/* One declared action with its default keys: the constants of build/gen/module_ids.h are of this type. */
struct dk_shortcut_def {
    uint32_t action;   /* hash of the action id of the `[[shortcut]]` entry */
    const char *label; /* the entry's label */
    dk_shortcut_keys keys[DK_SHORTCUT_DEVICES];
};

/* int32_t dk_shortcuts_open(dk_module_ctx *ctx, dk_shortcuts **out) and
   int32_t dk_shortcuts_bind(dk_shortcuts *sc, const dk_shortcut_def *def, dk_shortcuts_action_fn *on, dk_shortcuts_action_fn *off, void *arg): in <dk/gen/imports.h>.
   `dk_shortcuts_action_fn` is `void (void *arg, uint32_t index)`. A module has at most 4 bindings. */
#endif
