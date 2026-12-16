/* <dk/ui/layout/list_rows.h>: the rows of a list as boxes: one under the other from the top of the box at a pitch (<dk/ui/metrics/list.h>: DK_LIST_SETTINGS_PITCH for the stock settings list, DK_LIST_COMPACT_PITCH for the popup list), as wide as the box; a selection row component draws in each (its style's `pitch` is the pitch to pass). Stateless plain C; no allocation, no static state, no macro. */
#ifndef DK_UI_LAYOUT_LIST_ROWS_H
#define DK_UI_LAYOUT_LIST_ROWS_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/**
 * How many whole list rows fit in `box`.
 * @param box the list box; NULL gives 0
 * @param pitch the rows from one row to the next; below 1 gives 0
 * @return the rows that fit
 */
static inline uint32_t dk_layout_list_visible(const dk_canvas *box, int32_t pitch)
{
    return box && pitch > 0 ? box->height / (uint32_t)pitch : 0;
}

/**
 * The boxes of the first `n` rows of a list in `box`. A row that does not lie in the box is cut by it.
 * @param box the list box
 * @param pitch the rows from one row to the next; also the height of a row box
 * @param n the number of rows; 0 writes nothing
 * @param out room for `n` boxes; row k is `out[k]`
 */
static inline void dk_layout_list_rows(const dk_canvas *box, int32_t pitch, uint32_t n,
                                       dk_sub_canvas out[])
{
    if (!box || !out)
        return;
    if (pitch < 1)
        pitch = 1;
    for (uint32_t k = 0; k < n; k++) {
        int64_t y = (int64_t)k * pitch;
        out[k] = dk_canvas_sub(box, 0, y > DK_SUB_COORD_LIMIT ? DK_SUB_COORD_LIMIT : (int32_t)y,
                               (int32_t)box->width, pitch);
    }
}

#endif
