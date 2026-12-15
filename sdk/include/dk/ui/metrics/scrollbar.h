/* <dk/ui/metrics/scrollbar.h>: the scrollbar of a list as the stock compact menu draws it (finding 203 section 5 [V]; finding 188 section 3.1; CompactVerticalMenuView paint): a strip
   DK_LIST_SCROLL_W = 5 pixels wide, flush with the right edge of the list rectangle, and 1 pixel (DK_LIST_SCROLL_GAP) between the list and the strip. Some stock lists (sample, mod
   destination, machine) use a 4 pixel strip; this is the menu-style width. The stock bar has a dithered track and an outlined 5 pixel thumb, drawn only from 3 rows high, the thumb rounded half up with no minimum size (finding 203 section 5 [V]). The one source: the scrollbar component and the list area layout read it here. */
#ifndef DK_UI_METRICS_SCROLLBAR_H
#define DK_UI_METRICS_SCROLLBAR_H

enum {
    DK_LIST_SCROLL_W = 5, /* the scrollbar strip of the menus (finding 203 section 5) */
    DK_LIST_SCROLL_W_NARROW =
        4, /* the strip of the sample, machine and mod destination lists (finding 203 section 5) */
    DK_LIST_SCROLL_GAP = 1,  /* between the list and the strip */
    DK_LIST_SCROLL_MIN_H = 3 /* a strip shorter than this draws nothing (finding 203 section 5) */
};

#endif
