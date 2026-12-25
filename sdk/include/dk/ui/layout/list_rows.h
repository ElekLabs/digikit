/**
 * @file dk/ui/layout/list_rows.h
 * The list row functions divide a list box into rows, one below the other.
 *
 * Use them to draw a list. The distance from one row to the next is the `pitch` of your row style. Get the number of rows that fit with `dk_layout_list_visible`, then the boxes with `dk_layout_list_rows`.
 */
#ifndef DK_UI_LAYOUT_LIST_ROWS_H
#define DK_UI_LAYOUT_LIST_ROWS_H
/* For maintainers: the stock pitches are DK_LIST_SETTINGS_PITCH and DK_LIST_COMPACT_PITCH (<dk/ui/metrics/list.h>). */
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/**
 * Returns the number of whole rows that fit in `box`.
 * @param box the box of the list; NULL gives 0
 * @param pitch the rows from one row to the next; below 1 gives 0
 * @return the number of rows
 */
static inline uint32_t dk_layout_list_visible(const dk_canvas *box, int32_t pitch)
{
    return box && pitch > 0 ? box->height / (uint32_t)pitch : 0;
}

/**
 * Writes the boxes of the first `n` rows. The box cuts a row that does not fit.
 * @param box the box of the list; NULL writes nothing
 * @param pitch the rows from one row to the next, also the height of a row box; below 1 counts as 1
 * @param n the number of rows; 0 writes nothing
 * @param out room for `n` boxes; row k is `out[k]`; NULL writes nothing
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
