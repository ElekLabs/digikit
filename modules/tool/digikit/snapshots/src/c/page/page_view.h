/* page_view: the page as a view of the module: it opens from the DIGIKIT menu, gives its keys to snapshot_page and draws with page_screen. EDIT leaves the page and
   the menus for the firmware's page. */
#ifndef DK_SNAPSHOTS_PAGE_VIEW_H
#define DK_SNAPSHOTS_PAGE_VIEW_H
#include <dk/platform/input.h>
#include <dk/platform/ui.h>

#include "../snapshot/snapshots.h"

/* `input`: from dk_input_open, or 0 and the menus stay open over an EDIT. */
void page_view_init(dk_ui *ui, dk_input *input, uint32_t device, const snapshots_calls *calls);
/* The DIGIKIT menu row. During an EDIT it opens nothing. */
void page_view_open(void *arg);
/* A snapshot's key did `answer`: the open page shows it. 0 when the page is not open. */
int page_view_show(const snapshots_answer *answer);

#endif
