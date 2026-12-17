/* <dk/ui/metrics/page_dots.h>: the page dots of the stock screens (finding 203 section 7 [V]; finding 188): a column of one pixel per page, 7 rows apart, the current page a 3x3 square. The one source of
   the page dots component (<dk/ui/components/page_dots.h>). */
#ifndef DK_UI_METRICS_PAGE_DOTS_H
#define DK_UI_METRICS_PAGE_DOTS_H

enum {
    DK_PAGE_DOTS_PITCH = 7, /* rows from one dot to the next */
    DK_PAGE_DOTS_WIDTH =
        3 /* the columns of the dots column, and the side of the current page's square */
};

#endif
