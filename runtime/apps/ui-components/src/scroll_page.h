/* scroll_page.h (package-internal): a read-only text page that is taller than the box (an INFO page), drawn from its first row (`dk_scroll_page_draw`) or from the scroll component of a focus
   (`dk_focus_scroll_page_draw`, focus/focus_internal.h). The text is the caller's, pulled by line on every call: it holds no copy and has no size limit. The component wraps every line by the width of
   its box (at a space or after a '/', else where the text stops fitting), draws the rows from the page's first row at pitch 8 as compact rows (<dk/ui/components/column_row.h>) and a scroll bar at the right
   edge when the rows do not fit. The first row, UP, DOWN and the knob are the focus's (the scroll component). The drawing lives once in the system package (runtime/apps/ui-components/src/scroll_page.c);
   the chooser view of the part and the menu's ABOUT page use it. */
#ifndef DK_UI_PART_SCROLL_PAGE_H
#define DK_UI_PART_SCROLL_PAGE_H
#include <dk/platform/canvas.h>

/** The lines of a page, pulled on every call. The text of `line` stays valid until the next call of `line`. */
typedef struct dk_page_lines {
    uint32_t (*count)(void *arg);               /**< the lines now */
    const char *(*line)(void *arg, uint32_t i); /**< line `i` (below `count`), without a newline */
    void *arg;                                  /**< passed to both calls */
} dk_page_lines;

/**
 * Draws a text page in `c`, which is its box, from row `first` (no focus: the caller keeps the first row).
 * @param c the box; NULL draws nothing
 * @param lines the lines; NULL draws nothing
 * @param first the first row shown, after wrapping; past the last row shows nothing
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_scroll_page_draw(const dk_canvas *c, const dk_page_lines *lines, uint32_t first);
/** The next row of the line `text` from `*pos`, wrapped to `room` columns: its length. A line breaks at the last space or after the last '/' that fits, else where the text stops fitting (at
    least one character a row). `*pos` moves to the start of the next row, past the spaces of the break; it is the length of the line when the line is done. */
uint32_t dk_page_row(const dk_canvas *c, const char *text, uint32_t *pos, int32_t room);
#endif
