/* hint_view: the open hint: an overlay over the stock screen while the shortcut is held. It follows the active track. */
#ifndef HINT_VIEW_H
#define HINT_VIEW_H
#include <dk/platform/ui.h>

#include "track_names.h"

/* Keeps the UI handle and the names (both must outlive the module). */
void hint_view_init(dk_ui *ui, const track_names *names);

/* The shortcut's `on` and `off` (dk_shortcuts_action_fn): open and close the overlay. */
void hint_view_show(void *arg, uint32_t index);
void hint_view_hide(void *arg, uint32_t index);

#endif
