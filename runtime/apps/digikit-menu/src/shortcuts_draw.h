/* shortcuts_draw.h: the SHORTCUTS page drawn from its model (dksp_page.h). One function draws the whole screen: the title bar (SHORTCUTS, or SHORTCUTS > MODULE), the rows of the level as column rows
   (a module: its name, a mark, its number of actions; an action: its label, a mark, its keys) in the compact list's selection rows with the scroll bar at the right, and the bottom line in the hint
   strip's place (what the page says about the selected row). The stock confirm of a stock combination is not drawn here (the firmware's dialog). The view and the stories call it; it holds no state
   beyond the scroll of the selected row's label, which the caller owns. Hand-written. */
#ifndef SHORTCUTS_DRAW_H
#define SHORTCUTS_DRAW_H
#include <dk/ui/ui.h>
#include "dksp_page.h"

typedef struct shortcuts_screen {
    dk_scroll_text scroll; /* the selected row's label, when it does not fit */
} shortcuts_screen;

/* Starts a screen's scroll state. */
void shortcuts_screen_init(shortcuts_screen *s);

/* Draws `page` in `c`, the whole screen. `s` is the caller's, kept between draws. */
void shortcuts_draw(const dk_canvas *c, shortcuts_screen *s, const dksp_page *page);

#endif
