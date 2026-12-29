/**
 * @file dk/ui/layout/row_columns.h
 * The row column functions divide a list row into columns that line up in all rows.
 *
 * Use them when you draw rows with more than one text; `dk_column_row_draw` uses them for you. Give each column a fixed width or the flex rule. The first flex column takes the room that is left.
 *
 * Limits: when the fixed columns do not fit, the flex column gets no room and the row cuts the columns at its right edge.
 */
#ifndef DK_UI_LAYOUT_ROW_COLUMNS_H
#define DK_UI_LAYOUT_ROW_COLUMNS_H
#include <stdint.h>
#include <dk/platform/sub_canvas.h>

/** The width rule of a column. */
typedef enum dk_column_rule {
    DK_COLUMN_FIXED, /**< the column is `width` pixels wide */
    DK_COLUMN_FLEX   /**< the column takes the room that is left; `width` is not used */
} dk_column_rule;

/** One column of a row. */
typedef struct dk_column_spec {
    dk_column_rule rule; /**< the width rule */
    int32_t
        width; /**< the width of a fixed column in pixels; for a column as wide as its texts, use `dk_layout_widest_text` */
    int32_t gap_after; /**< the clear pixels after this column; not used for the last column */
} dk_column_spec;

/**
 * Returns the width of the widest text. Use it once for a list, and give the result to the column of every row.
 * @param c a canvas with the font of the list; NULL or a canvas without a `text_width` call gives 0
 * @param texts the texts that the column can show; a NULL entry is empty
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
 * Writes the box of each column, from left to right, as high as the row. The first flex column takes what the fixed columns and the gaps leave; a second flex column gets 0.
 * @param row the box of the row, without margins; NULL gives empty boxes, and you must not draw on them
 * @param count the number of columns
 * @param spec `count` columns
 * @param out room for `count` boxes; they are valid only while `row` is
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
