/* morph_view: the pass of the UI in which MORPH moves, from the module's start to its end. */
#ifndef DK_SNAPSHOTS_MORPH_VIEW_H
#define DK_SNAPSHOTS_MORPH_VIEW_H
#include <dk/ui/ui.h>

#include "../device/calls.h"

void morph_view_init(dk_ui *ui, const snapshots_calls *calls);
void morph_view_fini(void);

#endif
