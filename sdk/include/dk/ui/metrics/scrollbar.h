/* <dk/ui/metrics/scrollbar.h>: the scrollbar of a list as the stock compact menu draws it (finding 188 section 3.1, with the addresses; CompactVerticalMenuView paint): a strip
   DK_LIST_SCROLL_W = 5 pixels wide, flush with the right edge of the list rectangle, and 1 pixel (DK_LIST_SCROLL_GAP) between the list and the strip. Some stock lists (sample, mod
   destination, machine) use a 4 pixel strip; this is the menu-style width. The one source: the scrollbar component and the list area layout read it here. */
#ifndef DK_UI_METRICS_SCROLLBAR_H
#define DK_UI_METRICS_SCROLLBAR_H

enum {
    DK_LIST_SCROLL_W = 5,  /* the scrollbar strip */
    DK_LIST_SCROLL_GAP = 1 /* between the list and the strip */
};

#endif
