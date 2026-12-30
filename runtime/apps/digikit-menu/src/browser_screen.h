/* browser_screen.h: the MODULES browser's screen as a pure drawing of a state: the title bar, the browser list, the filter bar at the foot and the side panels, on the design system's components. The view
   (browser_view.h) fills a `browser_screen` from the model and calls `browser_screen_draw`; the menu stories include browser_screen.c and call the same function with fixture state, so the screen is
   composed once. Hand-written. */
#ifndef BROWSER_SCREEN_H
#define BROWSER_SCREEN_H
#include <dk/platform/canvas.h>
#include <dk/ui/ui.h>

/* What the screen shows. Nothing is owned here: the caller keeps every pointer valid for the call. */
typedef struct browser_screen {
    dk_browser_view
        list; /* the rows, the cursor and the empty text; `list.scroll` is set by the draw from `scroll` */
    dk_scroll_text *scroll; /* the scroll state of the cursor row's name (advanced by the draw) */
    const char *bar;        /* the text at the foot, or NULL for no bar */
    const dk_search_bar_style *bar_style; /* NULL: digikit's filter style */
    dk_scroll_text *bar_scroll;           /* the bar's scroll state (advanced by the draw) */
    const dk_side_panel_view
        *left; /* the left panel (open or its edge tab), or NULL when the screen has none */
    const dk_side_panel_view *right; /* the right panel, or NULL */
} browser_screen;

/* The rows the boxes of a frame hold: the list's and the open panel's (0 with no panel open). The view tells the model, so a FUNC move steps by what the screen shows. */
typedef struct browser_screen_rows {
    uint32_t list;
    uint32_t panel;
} browser_screen_rows;

/* Draws the screen on `c`, the whole screen. A side that has a panel leaves its edge for the panel's tab; the list ends above the bar, so its lowest row is cut there. Returns the rows the frame's boxes hold. */
browser_screen_rows browser_screen_draw(const dk_canvas *c, const browser_screen *s);

#endif
