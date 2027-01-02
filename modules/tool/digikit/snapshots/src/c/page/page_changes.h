/* page_changes: what the page does to the place under the cursor: COPY, PASTE, CLEAR, and the put back of an EDIT that broke off. Each reads the page again and
   says in the line what it did or why not. */
#ifndef DK_SNAPSHOTS_PAGE_CHANGES_H
#define DK_SNAPSHOTS_PAGE_CHANGES_H
#include "snapshot_page.h"

void snapshot_page_copy(snapshot_page *page, const snapshots_calls *calls);
/* In the place of what the page showed there; a place that holds another thing now is left as it is. */
void snapshot_page_paste(snapshot_page *page, const snapshots_calls *calls);
void snapshot_page_clear(snapshot_page *page, const snapshots_calls *calls);
/* Makes the snapshot under the cursor A or B of MORPH. */
void snapshot_page_set_a(snapshot_page *page, const snapshots_calls *calls);
void snapshot_page_set_b(snapshot_page *page, const snapshots_calls *calls);
/* Puts back what an EDIT that broke off left, and says why when it cannot. */
void snapshot_page_put_back(snapshot_page *page, const snapshots_calls *calls);

#endif
