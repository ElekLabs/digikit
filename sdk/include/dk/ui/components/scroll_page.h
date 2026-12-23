/* <dk/ui/components/scroll_page.h>: a read-only text page that is taller than the box (an INFO page), drawn by the module from its own first row (`dk_scroll_page_draw`) or from the scroll component of a focus (`dk_focus_scroll_page_draw`, <dk/ui/controls/focus.h>).
   The text is the module's: lines each ended by a newline. The component wraps every line by the width of its box (at a space or after a '/', else where the text stops fitting), so every page wraps the same way,
   draws the rows from the page's first row at pitch 8 as compact rows (<dk/ui/components/column_row.h>) and a scroll bar at the right edge when the rows do not fit. The first row, UP, DOWN and the knob
   are the focus's (the scroll component). The drawing lives once in the system package (runtime/apps/ui-components/src/scroll_page.c) and a module reaches it through the import declared below. */
#ifndef DK_UI_COMPONENTS_SCROLL_PAGE_H
#define DK_UI_COMPONENTS_SCROLL_PAGE_H
#include <dk/platform/canvas.h>

/**
 * Draws a text page in `c`, which is its box, from row `first` (no focus: the module keeps the first row). An import of the system package.
 * @param c the box; NULL draws nothing
 * @param text the lines, each ended by a newline ('\n'); NULL draws nothing
 * @param first the first row shown, after wrapping; past the last row shows nothing
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_scroll_page_draw(const dk_canvas *c, const char *text, uint32_t first);
#endif
