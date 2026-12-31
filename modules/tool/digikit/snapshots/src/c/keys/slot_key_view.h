/* slot_key_view: the keys of the snapshots on the device and the timer between them (slot_key.h). */
#ifndef DK_SNAPSHOTS_SLOT_KEY_VIEW_H
#define DK_SNAPSHOTS_SLOT_KEY_VIEW_H
#include <dk/platform/ui.h>

#include "slot_key.h"

/* Starts the timer. `show_on_page`: the open page takes what a key did. */
void slot_key_view_init(dk_ui *ui, int (*show_on_page)(const snapshots_answer *answer));
/* The key of snapshot `slot`, 1 to 16. */
void slot_key_view(uint8_t slot);
/* At unload: stops the timer. */
void slot_key_view_fini(void);

#endif
