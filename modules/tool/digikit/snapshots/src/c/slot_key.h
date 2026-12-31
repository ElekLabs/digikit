/* slot_key: the key of a snapshot, YES + TRIG n anywhere and YES on the page: on, or off when it is on. What it did is shown on the page when it is open, else as
   a note over the firmware's page. During an EDIT it does nothing. */
#ifndef DK_SNAPSHOTS_SLOT_KEY_H
#define DK_SNAPSHOTS_SLOT_KEY_H
#include "calls.h"

void slot_key_init(const snapshots_calls *calls);
/* The key of snapshot `slot`, 1 to 16. */
void slot_key(uint8_t slot);

#endif
