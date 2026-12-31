/* page_view: the page as a view of the module: it opens from the DIGIKIT menu, gives its keys to snapshot_page and draws with page_screen. */
#ifndef DK_SNAPSHOTS_PAGE_VIEW_H
#define DK_SNAPSHOTS_PAGE_VIEW_H
#include <dk/platform/ui.h>

#include "calls.h"

void page_view_init(dk_ui *ui, const snapshots_calls *calls);
/* The DIGIKIT menu row. */
void page_view_open(void *arg);

#endif
