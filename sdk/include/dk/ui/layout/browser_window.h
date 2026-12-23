/* <dk/ui/layout/browser_window.h>: which items of a browser list show where (finding 210): the cursor item is the one tall block and never moves; the items above it are the cursor - 1, - 2, ...
   and the items below it the cursor + 1, + 2, ..., each only while it exists, so near an end of the list the rows on that side stay blank. How many rows fit on a side is the box's geometry
   (`dk_layout_browser_above_fit`, `dk_layout_browser_below_fit`). Pure: no canvas. Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_BROWSER_WINDOW_H
#define DK_UI_LAYOUT_BROWSER_WINDOW_H
#include <stdint.h>

/** The rows a browser list shows: row k above shows item `cursor - k` (k = 1 .. above), row k below item `cursor + k`. */
typedef struct dk_browser_window {
    uint32_t cursor; /**< the cursor item (limited to the list); meaningless when `count` is 0 */
    uint32_t above;  /**< the rows above the block that show an item */
    uint32_t below;  /**< the rows below the block that show an item */
} dk_browser_window;

/**
 * The window of a list.
 * @param count the items in all; 0 gives no rows at all
 * @param cursor the cursor item; past the last item it uses the last one
 * @param above_fit the rows that fit above the block
 * @param below_fit the rows that fit below the block
 * @return the cursor and the rows shown on each side
 */
static inline dk_browser_window dk_layout_browser_window(uint32_t count, uint32_t cursor,
                                                         uint32_t above_fit, uint32_t below_fit)
{
    dk_browser_window w = {0, 0, 0};
    if (count == 0)
        return w;
    w.cursor = cursor < count ? cursor : count - 1;
    w.above = w.cursor < above_fit ? w.cursor : above_fit;
    w.below = count - 1 - w.cursor < below_fit ? count - 1 - w.cursor : below_fit;
    return w;
}

/**
 * The rows that fit above the block: those whose text box (`text_h` rows from its top row) reaches into the box. Row k's top row is `first_y - (k - 1) * pitch`.
 * @param first_y the top row of the row just above the block
 * @param pitch rows from one row to the next; below 1 gives 0
 * @param text_h the height of a row's text box
 * @return the rows
 */
static inline uint32_t dk_layout_browser_above_fit(int32_t first_y, int32_t pitch, int32_t text_h)
{
    uint32_t n = 0;
    if (pitch < 1)
        return 0;
    while (first_y - (int32_t)n * pitch + text_h > 0)
        n++;
    return n;
}

/**
 * The rows that fit below the block: those whose top row, `first_y + (k - 1) * pitch`, lies in the box (the last may be cut by its bottom edge).
 * @param first_y the top row of the row just below the block
 * @param pitch rows from one row to the next; below 1 gives 0
 * @param box_h the box's height
 * @return the rows
 */
static inline uint32_t dk_layout_browser_below_fit(int32_t first_y, int32_t pitch, int32_t box_h)
{
    uint32_t n = 0;
    if (pitch < 1)
        return 0;
    while (first_y + (int32_t)n * pitch < box_h)
        n++;
    return n;
}

#endif
