/**
 * @file dk/ui/components/column_row.h
 * A column row is one row of a list whose texts stand in aligned columns, for example a name and a value.
 *
 * Use it for a list with more than one text per row. Give `dk_column_row_draw` the width rule and the text of each column, and use the same rules for every row. One column can take the room that is left. In the selected row, its long text can scroll.
 *
 * Limits: at most 8 columns.
 */
#ifndef DK_UI_COMPONENTS_COLUMN_ROW_H
#define DK_UI_COMPONENTS_COLUMN_ROW_H
/* For maintainers: the drawing is in runtime/apps/ui-components/src/column_row.c, in the system package. The stock compact rows have one text column; the columns are the choice of digikit. */
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/row_columns.h>
#include <dk/ui/layout/text_fit.h>

/** The text of one column and its place in the column. */
typedef struct dk_column_cell {
    const char *text; /**< the text; NULL for none */
    dk_align_h
        align; /**< `DK_ALIGN_LEFT` or `DK_ALIGN_RIGHT`; the flex column always starts its text at its left edge */
} dk_column_cell;

/** What one row shows. The arrays have `count` entries, and they must stay valid during the call. */
typedef struct dk_column_row_view {
    const dk_glyph *
        glyph; /**< a glyph at the icon place of the style, for example a check mark; NULL for none */
    uint32_t count; /**< the number of columns, at most 8 */
    const dk_column_spec
        *spec; /**< the width rule of each column; use the same rules for every row of a list */
    const dk_column_cell *cell; /**< the text of each column */
} dk_column_row_view;

/** A mark of one character for a row in a list of keyboard shortcuts. A row shows one mark. When more than one applies, show the first in this order: clash, stock, page only, changed. */
typedef enum dk_column_mark {
    DK_COLUMN_MARK_NONE = 0,     /**< no mark */
    DK_COLUMN_MARK_CLASH = '!',  /**< the keys clash with another action */
    DK_COLUMN_MARK_STOCK = '*',  /**< the keys are the keys of the stock firmware */
    DK_COLUMN_MARK_PAGE = 'P',   /**< the action works on one page only */
    DK_COLUMN_MARK_CHANGED = '+' /**< the keys differ from the default keys */
} dk_column_mark;

#define DK_COLUMN_MARKS 4 /**< the number of marks in `dk_column_mark_table` */

/**
 * Returns the texts of all marks, for `dk_layout_widest_text`.
 * @return `DK_COLUMN_MARKS` static texts
 */
static inline const char *const *dk_column_mark_table(void)
{
    static const char *const marks[DK_COLUMN_MARKS] = {"!", "*", "P", "+"};
    return marks;
}

/**
 * Returns the text of a mark: one character.
 * @param mark the mark
 * @return a static text, or NULL for no mark
 */
static inline const char *dk_column_mark_text(dk_column_mark mark)
{
    const char *const *marks = dk_column_mark_table();
    for (uint32_t i = 0; i < DK_COLUMN_MARKS; i++)
        if ((int)marks[i][0] == (int)mark)
            return marks[i];
    return 0;
}

/**
 * Returns the width rule of the mark column: as wide as the widest mark, so it is the same in every row. Put this column after the label and before the keys.
 * @param c the box of the list; NULL or a box without a `text_width` call gives width 0
 * @param gap_after the pixels between this column and the next
 * @return the width rule
 */
static inline dk_column_spec dk_column_mark_spec(const dk_canvas *c, int32_t gap_after)
{
    dk_column_spec spec;
    spec.rule = DK_COLUMN_FIXED;
    spec.width = dk_layout_widest_text(c, dk_column_mark_table(), DK_COLUMN_MARKS);
    spec.gap_after = gap_after;
    return spec;
}

/**
 * Returns the part of the row where the columns stand: the row without the text margins of the style. Split it with `dk_layout_row_columns`.
 * @param c the box of the row; NULL gives an empty box, and you must not draw on it
 * @param view the row; not NULL
 * @param style the measurements; NULL for the one-line popup list style
 * @return the box; it is valid only while `c` is
 */
static inline dk_sub_canvas dk_column_row_room(const dk_canvas *c, const dk_column_row_view *view,
                                               const dk_selection_row_style *style)
{
    dk_selection_row_style stock;
    if (!style) {
        stock = dk_selection_row_style_stock_compact();
        style = &stock;
    }
    return dk_layout_inset(c, view->glyph ? style->text_x_icon : style->text_x, style->text_y,
                           style->text_x, 0);
}

/** Returns the index of the first flex column of `view`, or `view->count` when there is none. */
static inline uint32_t dk_column_row_flex(const dk_column_row_view *view)
{
    uint32_t i = 0;
    while (i < view->count && view->spec[i].rule != DK_COLUMN_FLEX)
        i++;
    return i;
}

/**
 * Moves the long text of the flex column in the selected row, for the time since the last call. Call it before the draw. A row with no flex column does not change.
 * @param c the box of the row; NULL does nothing
 * @param view the row; not NULL
 * @param scroll the scroll state of the selected row; NULL does nothing
 * @param style the measurements; NULL for the one-line popup list style. When `style->size` is too small, the call logs a warning and does nothing
 * @since runtime 0.20.4
 */
void dk_column_row_advance(const dk_canvas *c, const dk_column_row_view *view,
                           dk_scroll_text *scroll, const dk_selection_row_style *style);

/**
 * Draws one row in the box `c`: the glyph at the left, then the texts in their columns. The selected row is inverted. The call cuts a text that is too wide by whole characters.
 * @param c the box of the row; the call draws nothing when `c` is NULL, is empty or has no `fill_rect`, `invert_rect`, `text` or `text_width` call
 * @param view the row; not NULL; with more than 8 columns the call draws nothing
 * @param scroll the scroll state, for the selected row only; NULL shows the start of the text
 * @param selected not 0 for the selected row
 * @param style the measurements; NULL for the one-line popup list style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.4
 */
void dk_column_row_draw(const dk_canvas *c, const dk_column_row_view *view,
                        const dk_scroll_text *scroll, int selected,
                        const dk_selection_row_style *style);
#endif
