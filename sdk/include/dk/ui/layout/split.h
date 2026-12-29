/**
 * @file dk/ui/layout/split.h
 * The split functions divide a box into rows or columns.
 *
 * Use them to lay out a screen. You give an array for the boxes, and you draw in each box through `&out[k].canvas`. A size above 0 is fixed; parts with size 0 share the room that is left.
 *
 * @code
 * dk_sub_canvas rows[3], parts[2];
 * dk_layout_rows(&screen, 3, 1, rows);   // three rows with one pixel between them
 * const int32_t sizes[2] = { 9, 0 };
 * dk_layout_cols_sized(&rows[1].canvas, 2, 2, sizes, parts);   // a 9 pixel column, then the rest
 * @endcode
 *
 * Rules for every function:
 * - `n` = 0, or a NULL `box` or `out`, writes nothing. A `gap` below 0 counts as 0.
 * - The parts stand in order from the top or left edge, `gap` pixels apart. The box cuts a part that does not fit; a part can have size 0.
 * - When parts share room, their sizes differ by 1 pixel at most: the first parts get the pixels that remain.
 * - The boxes are valid only while `box` is.
 */
#ifndef DK_UI_LAYOUT_SPLIT_H
#define DK_UI_LAYOUT_SPLIT_H
#include <stddef.h>
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** The parts of `box` along one axis (`vertical` nonzero: rows, else columns); the one implementation behind the four public functions. */
static inline void dk_layout_split(const dk_canvas *box, uint32_t n, int32_t gap,
                                   const int32_t *sizes, int vertical, dk_sub_canvas *out)
{
    int64_t length, other, fixed = 0, share, base = 0, extra = 0, pos = 0;
    uint64_t flex = 0, seen = 0;
    uint32_t k;
    if (!box || !out || !n)
        return;
    length = vertical ? box->height : box->width;
    other = vertical ? box->width : box->height;
    gap = gap < 0 ? 0 : dk_sub_coord(gap);
    for (k = 0; k < n; k++) {
        int32_t s = sizes ? sizes[k] : 0;
        if (s > 0)
            fixed += dk_sub_coord(s);
        else
            flex++;
    }
    share = length - (int64_t)(n - 1u) * gap - fixed;
    if (share < 0)
        share = 0;
    if (flex) {
        base = share / (int64_t)flex;
        extra = share % (int64_t)flex;
    }
    for (k = 0; k < n; k++) {
        int32_t s = sizes ? sizes[k] : 0;
        int64_t size, left;
        if (s > 0) {
            size = dk_sub_coord(s);
        } else {
            size = base + ((int64_t)seen < extra ? 1 : 0);
            seen++;
        }
        if (pos > length)
            pos = length;
        left = length - pos;
        if (size > left)
            size = left;
        out[k] = vertical ? dk_canvas_sub(box, 0, (int32_t)pos, (int32_t)other, (int32_t)size)
                          : dk_canvas_sub(box, (int32_t)pos, 0, (int32_t)size, (int32_t)other);
        pos += size + gap;
    }
}

/**
 * Divides `box` into `n` rows of equal height, `gap` pixels apart.
 * @param box the box to divide
 * @param n the number of rows
 * @param gap the pixels between two rows
 * @param out room for `n` boxes, from top to bottom
 */
static inline void dk_layout_rows(const dk_canvas *box, uint32_t n, int32_t gap,
                                  dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, NULL, 1, out);
}

/**
 * Divides `box` into `n` columns of equal width, `gap` pixels apart.
 * @param box the box to divide
 * @param n the number of columns
 * @param gap the pixels between two columns
 * @param out room for `n` boxes, from left to right
 */
static inline void dk_layout_cols(const dk_canvas *box, uint32_t n, int32_t gap,
                                  dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, NULL, 0, out);
}

/**
 * Divides `box` into `n` rows with the heights that you give.
 * @param box the box to divide
 * @param n the number of rows
 * @param gap the pixels between two rows
 * @param sizes `n` heights in pixels; 0 or below shares the room that is left. NULL: all rows share
 * @param out room for `n` boxes, from top to bottom
 */
static inline void dk_layout_rows_sized(const dk_canvas *box, uint32_t n, int32_t gap,
                                        const int32_t sizes[], dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, sizes, 1, out);
}

/**
 * Divides `box` into `n` columns with the widths that you give.
 * @param box the box to divide
 * @param n the number of columns
 * @param gap the pixels between two columns
 * @param sizes `n` widths in pixels; 0 or below shares the room that is left. NULL: all columns share
 * @param out room for `n` boxes, from left to right
 */
static inline void dk_layout_cols_sized(const dk_canvas *box, uint32_t n, int32_t gap,
                                        const int32_t sizes[], dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, sizes, 0, out);
}

#endif
