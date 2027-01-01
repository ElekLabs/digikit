/* page_screen: draws the page: the 16 snapshots as the 16 TRIG keys. A dotted place is empty, a filled one is on in this pattern, the frame is the cursor. The view
   and the stories use it. */
#ifndef DK_SNAPSHOTS_PAGE_SCREEN_H
#define DK_SNAPSHOTS_PAGE_SCREEN_H
#include <dk/ui/ui.h>

/* What the page shows. Snapshots are numbered 1 to 16; bit n - 1 of `saved` is snapshot n. */
typedef struct page_screen {
    uint8_t cursor;
    uint8_t on;   /* 0 for none */
    uint8_t a, b; /* the ends of MORPH, 0 for none */
    uint16_t saved;
    const char *line;        /* the line under the title */
    uint8_t menu;            /* the menu is open */
    uint8_t row;             /* of the menu */
    const char *const *rows; /* the labels of the menu */
    uint8_t row_count;
} page_screen;

void page_screen_draw(const dk_canvas *canvas, const page_screen *screen);

#endif
