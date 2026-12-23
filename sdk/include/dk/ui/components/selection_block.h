/* <dk/ui/components/selection_block.h>: the tall selected item of the preset browser (finding 210): an inverted block that fills the box it is given, a top line in the small font (a `left` text at
   the left and a `right` text ending at the right, either may be NULL or empty: the stock has the bank and slot at the left and the category at the right, which are the caller's) and the `name` in
   the large font below it. The top line is a row of aligned columns (<dk/ui/components/column_row.h>: the left text, which takes the room, and the right text, which keeps its width): a longer left text ("TAKEN BY <module>") is cut by whole characters to the room the right text leaves, as a compact row's name is, and never overflows; it does not scroll (the name is the block's one scrolling text). A name wider than the box less its left
   column is cut by whole characters (the stock, finding 210), or, with the `scroll` style, shown from the offset of a caller-owned `dk_scroll_text` (<dk/ui/components/scroll_text.h>), which
   `dk_selection_block_advance` moves: a digikit choice, the stock paint has no scrolling. The box is the block of `dk_browser_list_draw`. */
#ifndef DK_UI_COMPONENTS_SELECTION_BLOCK_H
#define DK_UI_COMPONENTS_SELECTION_BLOCK_H
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/layout/row_columns.h>
#include <dk/ui/metrics/browser_list.h>

/** The measurements inside a block. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_selection_block_style {
    int32_t
        text_x; /**< the left column of the top line's left text and of the name; the right text ends this many columns from the box's right edge */
    int32_t top_y;  /**< the top line's text row */
    int32_t name_y; /**< the name's glyph box top row */
    int32_t
        scroll; /**< nonzero: a name that does not fit scrolls by the state given to the verbs; 0 cuts it (the stock) */
} dk_selection_block_style;

/**
 * The stock style (finding 210, <dk/ui/metrics/browser_list.h>).
 * @return the measurements
 */
static inline dk_selection_block_style dk_selection_block_style_stock(void)
{
    dk_selection_block_style s = {DK_BROWSER_BLOCK_TEXT_X, DK_BROWSER_BLOCK_TOP_Y,
                                  DK_BROWSER_BLOCK_NAME_Y, 0};
    return s;
}

/**
 * The stock style with the name scrolling when it does not fit (digikit's own choice).
 * @return the measurements
 */
static inline dk_selection_block_style dk_selection_block_style_scrolling(void)
{
    dk_selection_block_style s = dk_selection_block_style_stock();
    s.scroll = 1;
    return s;
}

/* Internal, not API: the box of the name inside the block box: its width is the room of the name. */
static inline dk_sub_canvas dk_selection_block_name_box(const dk_canvas *c,
                                                        const dk_selection_block_style *style)
{
    return dk_canvas_sub(c, style->text_x, style->name_y, (int32_t)c->width - style->text_x,
                         (int32_t)c->height - style->name_y);
}

/**
 * Advances the scrolling of the name by the block clock time since the last call (a style without `scroll` does nothing). The caller owns `state`; it starts again by itself when the name changes.
 * @param c the block's box; NULL does nothing
 * @param name the name; NULL is an empty one
 * @param state the scroll state; NULL does nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_selection_block_advance(const dk_canvas *c, const char *name,
                                              dk_scroll_text *state,
                                              const dk_selection_block_style *style)
{
    dk_selection_block_style stock;
    dk_sub_canvas box;
    if (!c)
        return;
    if (!style) {
        stock = dk_selection_block_style_stock();
        style = &stock;
    }
    if (!style->scroll)
        return;
    box = dk_selection_block_name_box(c, style);
    dk_scroll_text_advance_in(&box.canvas, DK_FONT_LARGE, name, state, 0);
}

/**
 * Draws the block in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param left the top line's left text; NULL for none; any length (cut by whole characters to the room the right text leaves, the gap kept)
 * @param right the top line's right text; NULL for none; kept whole (cut only when wider than the block itself)
 * @param name the name in the large font; NULL for none
 * @param state the scroll state of the name; NULL draws it from its start; ignored by a style without `scroll`
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_selection_block_draw(const dk_canvas *c, const char *left, const char *right,
                                           const char *name, const dk_scroll_text *state,
                                           const dk_selection_block_style *style)
{
    dk_selection_block_style stock;
    dk_selection_row_style line = dk_selection_row_style_stock_compact();
    dk_column_spec spec[2] = {{DK_COLUMN_FLEX, 0, 0}, {DK_COLUMN_FIXED, 0, 0}};
    dk_column_cell cell[2];
    dk_column_row_view view;
    dk_sub_canvas box;
    int32_t w;
    if (!c || !c->fill_rect || !c->invert_rect || !c->text || !c->text_width || !c->text_in ||
        c->width < 1 || c->height < 1)
        return;
    if (!style) {
        stock = dk_selection_block_style_stock();
        style = &stock;
    }
    w = (int32_t)c->width;
    c->fill_rect(c, 0, 0, w - 1, (int32_t)c->height - 1, 0);
    /* the top line: the right text at the right edge, whole; the left text takes the room that is left and is cut by whole characters, so a long one never reaches the right text */
    line.text_x = style->text_x;
    line.height = DK_BROWSER_ROW_PITCH;
    spec[0].gap_after = right && right[0] ? DK_BROWSER_BLOCK_TOP_GAP : 0;
    spec[1].width = right ? c->text_width(c, right) : 0;
    cell[0].text = left;
    cell[0].align = DK_ALIGN_LEFT;
    cell[1].text = right;
    cell[1].align = DK_ALIGN_RIGHT;
    view.glyph = 0;
    view.count = 2;
    view.spec = spec;
    view.cell = cell;
    box = dk_canvas_sub(c, 0, style->top_y, w, line.height);
    dk_column_row_draw(&box.canvas, &view, 0, 0, &line);
    box = dk_selection_block_name_box(c, style);
    dk_scroll_text_draw_in(&box.canvas, DK_FONT_LARGE, name, style->scroll ? state : 0);
    c->invert_rect(c, 0, 0, w - 1, (int32_t)c->height - 1);
}
#endif
