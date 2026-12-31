/* slot_key_view: the keys of the snapshots on the device (slot_key.h) and the timer of the watch (values/watch.h). */
#ifndef DK_SNAPSHOTS_SLOT_KEY_VIEW_H
#define DK_SNAPSHOTS_SLOT_KEY_VIEW_H
#include <dk/platform/ui.h>

#include "../device/calls.h"

/* Starts the watch's timer. */
void slot_key_view_init(dk_ui *ui, const snapshots_calls *calls);
/* The key of snapshot `slot`, 1 to 16. */
void slot_key_view(uint8_t slot);
/* Before the page reads or writes: what came since the last pass is looked at. */
void slot_key_view_catch_up(void);
/* At unload: stops the timer and frees what the watch holds. */
void slot_key_view_fini(void);

#endif
