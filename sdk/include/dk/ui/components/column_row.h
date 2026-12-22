/* <dk/ui/components/column_row.h>: one row of a list drawn as aligned columns (the check, the name and the kind tag of the modules list; the label and the value of an info page; a
   name and a sort key). The boxes come from <dk/ui/layout/row_columns.h>: the row is a selection row (<dk/ui/components/selection_row.h>) with an optional leading glyph (the check
   mark), and the columns lie in the room between its text margins. Each column shows one text, at the left or the right of its box and cut by whole characters. The first flex column is
   the one that gives way when the row is too narrow; when its row is selected it scrolls by the default rule (<dk/ui/components/scroll_text.h>, finding 209): the caller keeps one
   `dk_scroll_text` for the selected row, advances it with `dk_column_row_advance` and passes it to the draw; a row that is not selected passes NULL and shows the start of its text.
   The fixed columns are measured once per list (`dk_layout_widest_text`) so every row has the same boxes. Digikit's own row shape (the stock compact rows have one text column). */
#ifndef DK_UI_COMPONENTS_COLUMN_ROW_H
#define DK_UI_COMPONENTS_COLUMN_ROW_H
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/layout/align.h>
#include <dk/ui/layout/inset.h>
#include <dk/ui/layout/row_columns.h>
#include <dk/ui/layout/text_fit.h>

/** The text of one column and where it sits in the column's box (a left text starts at the box's left edge, a right one ends at its right edge). */
typedef struct dk_column_cell {
    const char *text; /**< the column's text; NULL for none */
    dk_align_h
        align; /**< `DK_ALIGN_LEFT` or `DK_ALIGN_RIGHT`; the flex column's text always starts at its left edge */
} dk_column_cell;

/** What one row shows. Plain data; the arrays have `count` entries and outlive the call. */
typedef struct dk_column_row_view {
    const dk_glyph
        *glyph;     /**< a glyph at the style's icon place (the check mark), or NULL for none */
    uint32_t count; /**< the columns */
    const dk_column_spec
        *spec; /**< the width rule of each column, the same for every row of a list */
    const dk_column_cell *cell; /**< the text of each column */
} dk_column_row_view;

/**
 * The mark of a row: one character before the keys column of a list of shortcuts (the SHORTCUTS page). A row shows one mark. When more than one applies, the first of this order shows: clash,
 * stock, page-only, changed. `DK_COLUMN_MARK_NONE` shows no character.
 */
typedef enum dk_column_mark {
    DK_COLUMN_MARK_NONE = 0,     /**< no mark */
    DK_COLUMN_MARK_CLASH = '!',  /**< the keys clash with another action; the first in the order */
    DK_COLUMN_MARK_STOCK = '*',  /**< the keys are the stock's own */
    DK_COLUMN_MARK_PAGE = 'P',   /**< the action works on one page only */
    DK_COLUMN_MARK_CHANGED = '+' /**< the keys differ from the default; the last in the order */
} dk_column_mark;

/* The texts of the marks: the one table both the mark's text and the widest text read. A mark's value is its character, so a text is found by it. */
#define DK_COLUMN_MARKS 4
static inline const char *const *dk_column_mark_table(void)
{
    static const char *const marks[DK_COLUMN_MARKS] = {"!", "*", "P", "+"};
    return marks;
}

/**
 * The text of a mark: a string of one character, or NULL for no mark. The text is static, so a row keeps no buffer for it.
 * @param mark the mark
 * @return the text, or NULL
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
 * The spec of the mark column, a fixed column as wide as the widest mark, so every row has the same box whatever its mark. Put it before the keys column and after the label column.
 * @param c the list's box; a NULL box or one without `text_width` gives a column of width 0
 * @param gap_after the pixels between the mark column and the next column
 * @return the spec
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
 * The room of the columns of a row: the row inset by the style's text margins (the left one after the glyph when there is one, the same at the right, the text's top row down).
 * The caller splits it with `dk_layout_row_columns` and keeps it alive while the column boxes are used.
 * @param c the row's box; NULL gives a box with no pixels that must not be drawn on
 * @param view the row
 * @param style the measurements; NULL for the stock compact row style
 * @return the room, borrowing `c`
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

/** The index of the first flex column of `view`, or `view->count` when there is none. */
static inline uint32_t dk_column_row_flex(const dk_column_row_view *view)
{
    uint32_t i = 0;
    while (i < view->count && view->spec[i].rule != DK_COLUMN_FLEX)
        i++;
    return i;
}

/**
 * Advances the scroll of the flex column's text of the selected row, in the column's box, by the block clock time since the last call. A row with no flex column does nothing.
 * @param c the row's box
 * @param view the row
 * @param scroll the state of the selected row's scroll; NULL does nothing
 * @param style the measurements; NULL for the stock compact row style
 */
static inline void dk_column_row_advance(const dk_canvas *c, const dk_column_row_view *view,
                                         dk_scroll_text *scroll,
                                         const dk_selection_row_style *style)
{
    dk_sub_canvas room, box[8];
    uint32_t flex;
    if (!c || !scroll || view->count > 8)
        return;
    flex = dk_column_row_flex(view);
    if (flex == view->count)
        return;
    room = dk_column_row_room(c, view, style);
    dk_layout_row_columns(&room.canvas, view->count, view->spec, box);
    dk_scroll_text_advance(&box[flex].canvas, view->cell[flex].text, scroll, 0);
}

/**
 * Draws one row in `c`, which is its box: the glyph at the left, the texts in their columns, the whole row inverted when selected. The bar is plain (not rounded), as the compact
 * list's. A fixed column's text that is wider than its box is cut by whole characters.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param view the row; at most 8 columns
 * @param scroll the scroll of the flex column's text, for the selected row; NULL shows the start of it
 * @param selected nonzero for the highlighted row
 * @param style the measurements; NULL for the stock compact row style
 */
static inline void dk_column_row_draw(const dk_canvas *c, const dk_column_row_view *view,
                                      const dk_scroll_text *scroll, int selected,
                                      const dk_selection_row_style *style)
{
    dk_selection_row_style stock;
    dk_sub_canvas room, box[8];
    char line[DK_SUB_TEXT_MAX + 1];
    uint32_t flex, n;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text || !c->text_width || c->width < 1 ||
        view->count > 8)
        return;
    if (!style) {
        stock = dk_selection_row_style_stock_compact();
        style = &stock;
    }
    dk_selection_row_draw(c, view->glyph, 0, 0, style);
    room = dk_column_row_room(c, view, style);
    dk_layout_row_columns(&room.canvas, view->count, view->spec, box);
    flex = dk_column_row_flex(view);
    for (uint32_t i = 0; i < view->count; i++) {
        const dk_canvas *b = &box[i].canvas;
        const char *text = view->cell[i].text;
        int32_t x = 0;
        if (!text)
            continue;
        if (i == flex) {
            dk_scroll_text_draw(b, text, scroll);
            continue;
        }
        n = dk_text_append(line, 0, DK_SUB_TEXT_MAX, text, DK_SUB_TEXT_MAX);
        dk_text_fit(
            b, line, n,
            (int32_t)b
                ->width); /* a fixed column's text that is wider than its box is cut by whole characters */
        if (view->cell[i].align == DK_ALIGN_RIGHT) {
            x = (int32_t)b->width - b->text_width(b, line);
            x = x < 0 ? 0 : x;
        }
        b->text(b, x, 0, line);
    }
    if (selected)
        c->invert_rect(c, 0, 0, (int32_t)c->width - 1, style->height - 1);
}
#endif
