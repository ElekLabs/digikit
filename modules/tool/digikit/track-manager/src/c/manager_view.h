/* manager_view: the open track manager: it owns the view and the cursor, takes the keys, and renames a track with the stock naming screen. */
#ifndef MANAGER_VIEW_H
#define MANAGER_VIEW_H
#include <dk/core/module.h>
#include <dk/platform/ui.h>

#include "track_names.h"

/* Keeps the UI handle, the names and the settings handle (all must outlive the module). `names` is saved under the key "names" after a rename. */
void manager_view_init(dk_ui *ui, track_names *names, dk_settings *settings);

/* Opens the screen on the active track (the SETTINGS row's `open`). */
void manager_view_open(void *arg);

#endif
