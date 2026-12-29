/**
 * @file dk/ui/components/selection_block.h
 * A selection block is the large inverted item of the preset browser: a small top line and a name in the large font.
 *
 * Use it for the selected item of a browser list. Give `dk_selection_block_draw` the box, the left and right text of the top line, and the name.
 *
 * `dk_selection_block_detail_draw` is the opened row of a detail list. It has rounded corners, corner texts or key caps, a name that scrolls and a state line.
 *
 * Limits: the block cuts a long name by whole characters. With the scrolling style, the name scrolls, and you keep its `dk_scroll_text` state.
 */
#ifndef DK_UI_COMPONENTS_SELECTION_BLOCK_H
#define DK_UI_COMPONENTS_SELECTION_BLOCK_H
/* For maintainers: the stock block is finding 210. The box is the block of `dk_browser_list_draw`. The scrolling is the choice of digikit; the stock cuts the name.
   The opened row of the detail list is digikit's own; its draw is runtime/apps/ui-components/src/selection_block_detail.c, compiled into whoever uses it. */
#include <dk/platform/canvas.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/key_caps.h>
#include <dk/ui/components/scroll_text.h>
#include <dk/ui/layout/row_columns.h>
#include <dk/ui/metrics/browser_list.h>
#include <dk/ui/metrics/detail_list.h>

/** The measurements of a selection block. Get the stock values with `dk_selection_block_style_stock`, change the fields that you need, and give the struct to `dk_selection_block_draw`. */
typedef struct dk_selection_block_style {
    int32_t
        text_x; /**< the left column of the top line and of the name; the right text ends this many columns from the right edge */
    int32_t top_y;  /**< the top row of the top line */
    int32_t name_y; /**< the top row of the name */
    int32_t scroll; /**< not 0: a name that does not fit scrolls; 0: the block cuts it */
} dk_selection_block_style;

/**
 * Returns the style of the stock block. It cuts a long name.
 * @return the style
 */
static inline dk_selection_block_style dk_selection_block_style_stock(void)
{
    dk_selection_block_style s = {DK_BROWSER_BLOCK_TEXT_X, DK_BROWSER_BLOCK_TOP_Y,
                                  DK_BROWSER_BLOCK_NAME_Y, 0};
    return s;
}

/**
 * Returns the stock style, but a long name scrolls.
 * @return the style
 */
static inline dk_selection_block_style dk_selection_block_style_scrolling(void)
{
    dk_selection_block_style s = dk_selection_block_style_stock();
    s.scroll = 1;
    return s;
}

/** Used by `dk_selection_block_draw`. Returns the box of the name in the block. */
static inline dk_sub_canvas dk_selection_block_name_box(const dk_canvas *c,
                                                        const dk_selection_block_style *style)
{
    return dk_canvas_sub(c, style->text_x, style->name_y, (int32_t)c->width - style->text_x,
                         (int32_t)c->height - style->name_y);
}

/**
 * Moves a long name for the time since the last call. It does nothing when `style->scroll` is 0.
 * @param c the box of the block; NULL does nothing
 * @param name the name; NULL is an empty name
 * @param state the scroll state that you keep; a new name starts again from its start; NULL does nothing
 * @param style the measurements; NULL for the stock style, which does not scroll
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
 * Draws the block in the box `c`.
 * @param c the box; the call draws nothing when `c` is NULL, is empty or has no `fill_rect`, `invert_rect`, `text`, `text_width` or `text_in` call
 * @param left the left text of the top line; NULL for none. The call cuts it to the room that the right text leaves
 * @param right the right text of the top line; NULL for none. It is cut only when it is wider than the block
 * @param name the name, in the large font; NULL for none
 * @param state the scroll state of the name; NULL shows the start of the name. Used only when `style->scroll` is not 0
 * @param style the measurements; NULL for the stock style
 * @since runtime 0.20.4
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
    /* the top line: the right text at the right edge, the left text in the room that is left */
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

/** What an opened row shows. All members zero shows an empty block. */
typedef struct dk_selection_block_detail {
    const char
        *left; /**< the text at the top left; NULL for none. When it is NULL, `chord` shows there */
    dk_key_chord chord; /**< the keys at the top left, as small caps; a count of 0 for none */
    const char *right;  /**< the text at the top right; NULL for none */
    const char *
        state; /**< the line below the name; NULL for none. With it, the block needs `DK_DETAIL_BLOCK_STATE_H` rows */
    int32_t signal; /**< not 0: a small square after the top left shows that a message came in */
    uint32_t
        device; /**< the device number, from `dk_module_ctx_device`; the names of the keys depend on it */
} dk_selection_block_detail;

/**
 * Draws an opened row in the box `c`. The box is usually `DK_DETAIL_BLOCK_W` columns and `DK_DETAIL_BLOCK_H` or `DK_DETAIL_BLOCK_STATE_H` rows.
 * @param c the box; NULL or a canvas without the calls that the block needs draws nothing
 * @param detail the corner texts and the state line; NULL draws the name only
 * @param name the name, in the large font; NULL for none
 * @param scroll the scroll state of the name, which `dk_selection_block_detail_advance` moves; NULL shows the start of the name
 */
void dk_selection_block_detail_draw(const dk_canvas *c, const dk_selection_block_detail *detail,
                                    const char *name, const dk_scroll_text *scroll);

/**
 * Moves a long name of an opened row for the time since the last call.
 * @param c the box of the block; NULL does nothing
 * @param name the name; NULL is an empty name
 * @param state the scroll state that you keep; NULL does nothing
 */
void dk_selection_block_detail_advance(const dk_canvas *c, const char *name, dk_scroll_text *state);
#endif
