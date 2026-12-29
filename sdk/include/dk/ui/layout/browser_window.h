/**
 * @file dk/ui/layout/browser_window.h
 * The browser window functions find which items of a list show above and below the cursor in the preset browser layout.
 *
 * Use them for a list where the selected item stays in one place and the list moves around it; `dk_browser_list_draw` uses them for you. Near the start or end of the list, some rows stay empty. The functions do not draw.
 */
#ifndef DK_UI_LAYOUT_BROWSER_WINDOW_H
#define DK_UI_LAYOUT_BROWSER_WINDOW_H
/* For maintainers: the stock browser is finding 210. */
#include <stdint.h>

/** The rows that show an item: row k above the cursor shows item `cursor - k`, row k below shows item `cursor + k`, k from 1. */
typedef struct dk_browser_window {
    uint32_t cursor; /**< the cursor item; not used when the list is empty */
    uint32_t above;  /**< the number of rows above the selected item that show an item */
    uint32_t below;  /**< the number of rows below the selected item that show an item */
} dk_browser_window;

/**
 * Returns the rows to show.
 * @param count the number of items; 0 gives no rows
 * @param cursor the cursor item; a value after the last item counts as the last
 * @param above_fit the rows that fit above the selected item
 * @param below_fit the rows that fit below the selected item
 * @return the cursor and the number of rows on each side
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
 * Returns the number of rows that fit above the selected item. A row counts when a part of its text is in the box.
 * @param first_y the top row of the row just above the selected item
 * @param pitch the rows from one row to the next; below 1 gives 0
 * @param text_h the height of the text of a row
 * @return the number of rows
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
 * Returns the number of rows that fit below the selected item. A row counts when its top row is in the box, so the box can cut the last one.
 * @param first_y the top row of the row just below the selected item
 * @param pitch the rows from one row to the next; below 1 gives 0
 * @param box_h the height of the box
 * @return the number of rows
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
