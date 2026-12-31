/* opened_screen: draws an opened snapshot: the list of its knobs under "3: TRACK 1", the panel of the filter or of the menu, or the page of an empty place. */
#ifndef DK_SNAPSHOTS_OPENED_SCREEN_H
#define DK_SNAPSHOTS_OPENED_SCREEN_H
#include <dk/ui/components/detail_list.h>

#include "opened_snapshot.h"

/* Also tells the focus how many rows show, and moves a long name with `scroll`. */
void opened_screen_draw(const dk_canvas *canvas, opened_snapshot *opened,
                        const snapshots_calls *calls, dk_scroll_text *scroll);

#endif
