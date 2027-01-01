/* opened_fill: the screen of an opened snapshot from its state: the knobs with their tracks under "3: TRACK 1", the panel that is open, or the page of an empty
   place. */
#ifndef DK_SNAPSHOTS_OPENED_FILL_H
#define DK_SNAPSHOTS_OPENED_FILL_H
#include <dk/ui/components/detail_list.h>

#include "opened_snapshot.h"

/* Draws it. Also tells the focus how many rows show. */
void opened_fill_draw(const dk_canvas *canvas, opened_snapshot *opened,
                      const snapshots_calls *calls, dk_scroll_text *scroll);

#endif
