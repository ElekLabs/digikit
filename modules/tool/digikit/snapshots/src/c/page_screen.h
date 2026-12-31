/* page_screen: draws the page: the 16 snapshots as the 16 TRIG keys. A dotted place is empty, a filled one is on in this pattern, the frame is the cursor. The view
   and the stories use it. */
#ifndef DK_SNAPSHOTS_PAGE_SCREEN_H
#define DK_SNAPSHOTS_PAGE_SCREEN_H
#include <dk/ui/ui.h>

#include "snapshot_page.h"

void page_screen_draw(const dk_canvas *canvas, const snapshot_page *page);

#endif
