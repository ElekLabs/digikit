/* Module code runs as its module (the one pair behind every callback of core/ui). A callback that a module gave core/ui (a view's draw, a timer, a dialog's `done`, a row's action)
   is called between `ui_owner_enter(owner)` and `ui_owner_leave(token)`: the runtime then names the module as the running source, so what the callback logs, a service call that checks
   its caller (the sequencer's claim) and a crash record are the module's and not core/ui's. `owner` is the owner key core/ui stores (`owner_of(ui)`, the owner id of the record plus one);
   0 and the handle of the core modules (`dk_ui_core_handle`) have no module: nothing is entered and the callback runs as it did. The token gives back what ran before, so calls nest. */
#ifndef DK_UI_OWNER_CALL_H
#define DK_UI_OWNER_CALL_H
#include <stdint.h>

uint32_t ui_owner_enter(uintptr_t owner);
void ui_owner_leave(uint32_t token);

#endif
