/* shortcuts_draw.h: the SHORTCUTS page drawn from its model (dksp_page.h). One function draws the whole screen: the title, the list of actions grouped by module on the SDK's browser list (a header row
   for each module, then its actions: label and keys on a short row; keys or who holds them, marks and label in the cursor's block), and the hint strip that says what the keys do now. The stock confirm of a
   stock combination is not drawn here (the firmware's dialog). The view and the stories call it; it holds no state beyond the scroll of the block's label, which the caller owns.
   Hand-written. */
#ifndef SHORTCUTS_DRAW_H
#define SHORTCUTS_DRAW_H
#include <dk/ui/ui.h>
#include "dksp_page.h"

enum { SHORTCUTS_ROWS_MAX = 64 /* the rows the screen holds: a page with more is not drawn */ };

/* The rows as the list component takes them: text for the browser items, copied from the model at each draw. */
typedef struct shortcuts_screen {
    dk_browser_item items[SHORTCUTS_ROWS_MAX];
    dksp_row rows[SHORTCUTS_ROWS_MAX];
    char taken[SHORTCUTS_ROWS_MAX][48]; /* "TAKEN BY <module>" of a clashing row */
    dk_scroll_text scroll;              /* the block's label, when it does not fit */
} shortcuts_screen;

/* Starts a screen's scroll state. */
void shortcuts_screen_init(shortcuts_screen *s);

/* Draws `page` in `c`, the whole screen. `s` is the caller's, kept between draws. */
void shortcuts_draw(const dk_canvas *c, shortcuts_screen *s, const dksp_page *page);

#endif
