/* <dk/ui/layout/row_columns.h>: the columns of a list row, aligned over the rows of a list. Layout in the horizontal direction: a row box and one spec per column give one box per
   column. A column's width has one of two rules: fixed (a number of pixels, which is also what a "fit to the widest text" column is: measure the texts of the whole list once with
   `dk_layout_widest_text` and pass the result, so every row of the list gets the same column) or flex (the first flex column takes the room the others leave). When the columns do not
   fit the row, the flex column is the one that is cut (down to 0 pixels), so the fixed columns stay whole; a column that begins past the right edge of the row is cut by the row's own box
   when drawn. Each column is followed by a clear gap (`gap_after`, not after the last). Where a text sits in its box (left or right) is the component's concern
   (<dk/ui/components/column_row.h>). Digikit's own layout (the stock compact rows have one text column). Stateless plain C over <dk/platform/sub_canvas.h>; no allocation, no static
   state, no macro. */
#ifndef DK_UI_LAYOUT_ROW_COLUMNS_H
#define DK_UI_LAYOUT_ROW_COLUMNS_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** How a column's width is decided. */
typedef enum dk_column_rule {
    DK_COLUMN_FIXED, /**< `width` pixels, whole whatever the room */
    DK_COLUMN_FLEX   /**< the room the other columns leave; `width` is ignored */
} dk_column_rule;

/** One column of a row. Plain data. */
typedef struct dk_column_spec {
    dk_column_rule rule; /**< how the width is decided */
    int32_t
        width; /**< pixels of a fixed column (`dk_layout_widest_text` for a column that fits its texts) */
    int32_t gap_after; /**< clear pixels between this column and the next; unused after the last */
} dk_column_spec;

/**
 * The widest of `texts` in the canvas's font: the width of a column that fits its texts. Measure once per list and put the result in every row's spec.
 * @param c any canvas of the list's font; NULL or a canvas without `text_width` gives 0
 * @param texts the texts that can appear in the column; NULL entries count as empty
 * @param count the number of texts
 * @return the width in pixels
 */
static inline int32_t dk_layout_widest_text(const dk_canvas *c, const char *const *texts,
                                            uint32_t count)
{
    int32_t widest = 0;
    if (!c || !c->text_width)
        return 0;
    for (uint32_t i = 0; i < count; i++) {
        int32_t w = texts[i] ? c->text_width(c, texts[i]) : 0;
        widest = w > widest ? w : widest;
    }
    return widest;
}

/**
 * The boxes of the columns of a row, left to right, each as high as `row`. A fixed column is `width` wide. The first flex column takes what is left of the row after the fixed
 * columns and every gap (0 when nothing is left); a second flex column gets 0. With no flex column the columns keep their widths and the row's right part stays empty.
 * @param row the row's box (inset it first for the margins); NULL gives `count` boxes with no pixels that must not be drawn on
 * @param count the number of columns
 * @param spec `count` specs
 * @param out `count` boxes, valid only while `row` lives
 */
static inline void dk_layout_row_columns(const dk_canvas *row, uint32_t count,
                                         const dk_column_spec *spec, dk_sub_canvas *out)
{
    const int32_t w = row ? (int32_t)row->width : 0, h = row ? (int32_t)row->height : 0;
    int64_t left = w, x = 0;
    int flex_seen = 0;
    for (uint32_t i = 0; i < count; i++) {
        left -= spec[i].rule == DK_COLUMN_FIXED && spec[i].width > 0 ? spec[i].width : 0;
        left -= i + 1 < count ? spec[i].gap_after : 0;
    }
    left = left < 0 ? 0 : left;
    for (uint32_t i = 0; i < count; i++) {
        int64_t cw = spec[i].width > 0 ? spec[i].width : 0;
        if (spec[i].rule == DK_COLUMN_FLEX) {
            cw = flex_seen ? 0 : left;
            flex_seen = 1;
        }
        out[i] = dk_canvas_sub(row, (int32_t)(x > INT32_MAX ? INT32_MAX : x), 0, (int32_t)cw, h);
        x += cw + (i + 1 < count && spec[i].gap_after > 0 ? spec[i].gap_after : 0);
    }
}

#endif
