/* <dk/ui/layout/split.h>: divide a box into rows or columns. A box is any `dk_canvas` (a screen, a page, or a `dk_sub_canvas` of <dk/platform/sub_canvas.h>); the parts are
   written as boxes of it into an array the caller provides, in the box's own coordinates, and a component draws in each part through `&out[k].canvas`. Stateless plain C:
   no allocation, no static state, no macro. The boxes depend on `box`; they must not outlive it (see <dk/platform/sub_canvas.h>).

     dk_sub_canvas rows[3];
     dk_layout_rows(&screen, 3, 1, rows);   // three rows with one pixel between them
     const int32_t sizes[2] = { 9, 0 };
     dk_layout_cols_sized(&rows[1].canvas, 2, 2, sizes, parts);   // a 9 pixel column, then the rest

   Rules, for every function here:
   - n = 0 writes nothing. A NULL `box` or `out` writes nothing. A `gap` below 0 counts as 0.
   - The parts run from the box's top (rows) or left (columns) edge in order, `gap` pixels apart, and never leave the box: a part is cut to what remains of the box (it
     may be 0 pixels), and a part that starts past the end sits at the end with size 0. A box with no pixels (width or height 0) gives parts with no pixels.
   - Equal split (`dk_layout_rows`, `dk_layout_cols`): the space left after the gaps is shared by the n parts. Rounding rule: every part gets the floor of the share and
     the remainder (less than n pixels) is spread one pixel each over the first parts, so no two parts differ by more than one pixel and the parts and gaps fill the
     box exactly (when the gaps fit).
   - Sized split (`..._sized`): `sizes[k]` above 0 is a fixed size in pixels, 0 (or below) a flexible part. The flexible parts share the pixels left after the gaps and the
     fixed parts, by the rounding rule above (the remainder goes to the first flexible parts); with nothing left they are 0 pixels. A fixed part larger than what remains
     is cut to what remains. `sizes` has n entries; NULL counts as all flexible.
   - The other dimension of every part is the box's: rows are as wide as the box, columns as high. */
#ifndef DK_UI_LAYOUT_SPLIT_H
#define DK_UI_LAYOUT_SPLIT_H
#include <stddef.h>
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/* The parts of `box` along one axis (`vertical` nonzero: rows, else columns); the one implementation behind the four public functions. */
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
 * Divides `box` into `n` rows of equal height, `gap` pixels apart (rounding rule in the file comment: the remainder is spread one pixel each over the first rows).
 * @param box the box to divide
 * @param n the number of rows; 0 writes nothing
 * @param gap pixels between two rows; below 0 counts as 0
 * @param out room for `n` boxes; row k is `out[k]`, top to bottom
 */
static inline void dk_layout_rows(const dk_canvas *box, uint32_t n, int32_t gap,
                                  dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, NULL, 1, out);
}

/**
 * Divides `box` into `n` columns of equal width, `gap` pixels apart (same rounding rule as `dk_layout_rows`).
 * @param box the box to divide
 * @param n the number of columns; 0 writes nothing
 * @param gap pixels between two columns; below 0 counts as 0
 * @param out room for `n` boxes; column k is `out[k]`, left to right
 */
static inline void dk_layout_cols(const dk_canvas *box, uint32_t n, int32_t gap,
                                  dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, NULL, 0, out);
}

/**
 * Divides `box` into `n` rows of the given heights: a height above 0 is fixed, 0 shares the rest (rules in the file comment).
 * @param box the box to divide
 * @param n the number of rows; 0 writes nothing
 * @param gap pixels between two rows; below 0 counts as 0
 * @param sizes `n` heights in pixels, 0 (or below) for a flexible row; NULL for all flexible
 * @param out room for `n` boxes, top to bottom
 */
static inline void dk_layout_rows_sized(const dk_canvas *box, uint32_t n, int32_t gap,
                                        const int32_t sizes[], dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, sizes, 1, out);
}

/**
 * Divides `box` into `n` columns of the given widths: a width above 0 is fixed, 0 shares the rest (rules in the file comment).
 * @param box the box to divide
 * @param n the number of columns; 0 writes nothing
 * @param gap pixels between two columns; below 0 counts as 0
 * @param sizes `n` widths in pixels, 0 (or below) for a flexible column; NULL for all flexible
 * @param out room for `n` boxes, left to right
 */
static inline void dk_layout_cols_sized(const dk_canvas *box, uint32_t n, int32_t gap,
                                        const int32_t sizes[], dk_sub_canvas out[])
{
    dk_layout_split(box, n, gap, sizes, 0, out);
}

#endif
