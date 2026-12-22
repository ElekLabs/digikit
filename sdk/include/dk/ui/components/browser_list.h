/* <dk/ui/components/browser_list.h>: the stock preset browser's list (finding 210 [D]), filling the box it is given (the stock: the screen under the title bar): the cursor item as one tall inverted block
   (<dk/ui/components/selection_block.h>) that never moves, compact one-line rows above and below it at pitch 6 (the items before and after the cursor, as many as the box holds; near an end of the list the
   rows on that side stay blank), and the scroll bar (<dk/ui/components/scrollbar.h>) at the right edge when there are more items than the one block. An item has two texts for the top line, `left` and
   `right` (either may be NULL: the stock has bank and slot, and the category) and a `name`; a compact row shows `left`, a space and `name`. An empty list draws `empty` centred. Which rows show is
   `dk_layout_browser_window` (<dk/ui/layout/browser_window.h>). The title bar and the panel tab are the screen's, drawn by their components. The compact rows are rows of aligned columns (<dk/ui/components/column_row.h>: the bank and slot measured over the rows shown, a gap, the name), the same piece as the block's top line. */
#ifndef DK_UI_COMPONENTS_BROWSER_LIST_H
#define DK_UI_COMPONENTS_BROWSER_LIST_H
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_block.h>
#include <dk/ui/layout/browser_window.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/browser_list.h>

/** One item of a browser list. */
typedef struct dk_browser_item {
    const char *left;  /**< the top line's left text (stock: bank and slot); NULL for none */
    const char *name;  /**< the name */
    const char *right; /**< the top line's right text (stock: the category); NULL for none */
    const dk_glyph *
        mark; /**< a glyph before the compact row's name (a check mark); NULL for none (the style's text column leaves its room) */
    const char *tag; /**< the compact row's text at its right edge (a short kind); NULL for none */
    int32_t
        header; /**< nonzero: a group header (a module's name over its rows), not an item: the row shows only `name` and a rule, never `left`, `right`, `mark` or `tag`, and the cursor never rests on it (`dkcontrols::ListCursor::select_over`). Set by `dk_browser_item_header`, never by hand. */
} dk_browser_item;

/**
 * A normal row (an item): the five texts and the mark, `header` zero. The one way to fill an item field by field on the stack: a `dk_browser_item` declared and then set member by
 * member holds whatever the stack held in the members not set, and a stray nonzero `header` turns the row into a header the cursor cannot rest on.
 * @param left the compact row's bank and slot (the block's top line at the left); NULL for none
 * @param name the item's name
 * @param right the block's top line at the right; NULL for none
 * @param mark a glyph before the compact row's name; NULL for none
 * @param tag the compact row's text at its right edge; NULL for none
 * @return the item
 */
static inline dk_browser_item dk_browser_item_make(const char *left, const char *name,
                                                   const char *right, const dk_glyph *mark,
                                                   const char *tag)
{
    dk_browser_item it = {0};
    it.left = left;
    it.name = name;
    it.right = right;
    it.mark = mark;
    it.tag = tag;
    return it;
}

/**
 * A group header: `name` and a rule, every other member zero, `header` set.
 * @param name the group's name (a module's name)
 * @return the header row
 */
static inline dk_browser_item dk_browser_item_header(const char *name)
{
    dk_browser_item it = {0};
    it.name = name;
    it.header = 1;
    return it;
}

/** What a browser list shows. */
typedef struct dk_browser_view {
    const dk_browser_item *items; /**< the items; unused when `count` is 0 */
    uint32_t count;               /**< the items in all */
    uint32_t cursor;              /**< the item in the block; past the last item it clamps to it */
    const char *empty;            /**< the text of an empty list, centred; NULL for none */
    const dk_scroll_text *
        scroll; /**< the scroll state of the block's name (the caller's; see `dk_browser_list_advance`); NULL draws it from its start */
} dk_browser_view;

/** The measurements of a browser list. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_browser_list_style {
    int32_t block_y; /**< the block's top row in the box */
    int32_t block_h; /**< the block's rows */
    int32_t block_x; /**< the block's left column in the list area */
    int32_t above_y; /**< the top row of the compact row just above the block */
    int32_t below_y; /**< the top row of the compact row just below the block */
    int32_t gap;     /**< pixels between a compact row's left text and its name */
    int32_t
        row_left; /**< nonzero: a compact row shows the item's `left` text before its name (the stock); 0 leaves it to the block */
    int32_t
        tag_gap; /**< pixels between a compact row's name and its `tag`, when a row shown has one */
    dk_selection_row_style
        row; /**< the compact rows: `pitch` is the distance between rows, `height` the rows one draws */
    dk_selection_block_style block; /**< the block's style */
    dk_scrollbar_style scrollbar;   /**< the scroll bar's style */
} dk_browser_list_style;

/**
 * The stock style (finding 210, <dk/ui/metrics/browser_list.h>).
 * @return the measurements
 */
static inline dk_browser_list_style dk_browser_list_style_stock(void)
{
    dk_browser_list_style s;
    s.block_y = DK_BROWSER_BLOCK_Y;
    s.block_h = DK_BROWSER_BLOCK_H;
    s.block_x = DK_BROWSER_BLOCK_X;
    s.above_y = DK_BROWSER_ABOVE_Y;
    s.below_y = DK_BROWSER_BELOW_Y;
    s.gap = DK_BROWSER_ROW_GAP;
    s.row_left = 1;
    s.tag_gap = DK_BROWSER_TAG_GAP;
    s.row = dk_selection_row_style_stock_compact();
    s.row.pitch = DK_BROWSER_ROW_PITCH;
    s.row.height = DK_BROWSER_ROW_PITCH;
    s.row.text_x = DK_BROWSER_ROW_X;
    s.block = dk_selection_block_style_stock();
    s.scrollbar = dk_scrollbar_style_stock();
    s.scrollbar.when_fits = 1; /* drawn whenever the list has an item (finding 210) */
    return s;
}

/**
 * The style of digikit's check lists in the browser's layout (the proposed MODULES list): the stock measurements, compact rows of a check mark column, the name and a tag at the right (the
 * `left` text stays in the block), and the block's name scrolling when it does not fit.
 * @return the measurements
 */
static inline dk_browser_list_style dk_browser_list_style_checks(void)
{
    dk_browser_list_style s = dk_browser_list_style_stock();
    const dk_check_list_style marks = dk_check_list_style_of(&s.row);
    s.row_left = 0;
    s.row.icon_x = marks.mark_x;
    s.row.icon_y = marks.mark_y;
    s.row.text_x_icon = marks.text_x;
    s.row.text_x = marks.text_x;
    s.block = dk_selection_block_style_scrolling();
    return s;
}

enum { DK_BROWSER_ROWS_MAX = 16 /* the compact rows one list draws, the most */ };

/* Internal to dk_browser_list_draw, not API: a group header's row in its own box: the name cut by whole characters to the row's text room, then a one pixel rule across what is left to the right margin (the design system's list style has no stock header to follow: the stock's grouped list, GroupedModDestListView, names its group in a side column instead). */
static inline void dk_browser_list_header_row(const dk_canvas *c, const dk_browser_item *it,
                                              const dk_browser_list_style *style)
{
    char line[DK_SUB_TEXT_MAX + 1];
    int32_t room = (int32_t)c->width - 2 * style->row.text_x, w, from;
    uint32_t n = dk_text_append(line, 0, DK_SUB_TEXT_MAX, it->name, DK_SUB_TEXT_MAX);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, style->row.height - 1, 0);
    dk_text_fit(c, line, n, room);
    c->text(c, style->row.text_x, style->row.text_y, line);
    w = line[0] ? c->text_width(c, line) : 0;
    from = style->row.text_x + w + DK_BROWSER_HEADER_GAP;
    if (from <= (int32_t)c->width - style->row.text_x - 1)
        c->fill_rect(c, from, style->row.text_y + DK_BROWSER_HEADER_RULE_Y,
                     (int32_t)c->width - style->row.text_x - 1,
                     style->row.text_y + DK_BROWSER_HEADER_RULE_Y, 1);
}

/* Internal to dk_browser_list_draw, not API: the text of a column of the rows' aligned columns (the bank and slot, the tag): a header has none. */
static inline const char *dk_browser_list_column(const char *text, const dk_browser_item *it)
{
    return it->header ? 0 : text;
}

/* Internal to dk_browser_list_draw, not API: one compact row in its own box: the mark, the bank and slot in a column of `left_w` and the gap (a style with `row_left`), the name in the flex column, the gap and the tag in a column of `tag_w` (when a row shown has one). */
static inline void dk_browser_list_row(const dk_canvas *c, const dk_browser_item *it,
                                       int32_t left_w, int32_t tag_w,
                                       const dk_browser_list_style *style)
{
    dk_column_spec spec[3];
    dk_column_cell cell[3];
    dk_column_row_view view;
    uint32_t n = 0;
    if (it->header) {
        dk_browser_list_header_row(c, it, style);
        return;
    }
    if (style->row_left) {
        spec[n].rule = DK_COLUMN_FIXED;
        spec[n].width = left_w;
        spec[n].gap_after = style->gap;
        cell[n].text = it->left;
        cell[n++].align = DK_ALIGN_LEFT;
    }
    spec[n].rule = DK_COLUMN_FLEX;
    spec[n].width = 0;
    spec[n].gap_after = tag_w ? style->tag_gap : 0;
    cell[n].text = it->name;
    cell[n++].align = DK_ALIGN_LEFT;
    if (tag_w) {
        spec[n].rule = DK_COLUMN_FIXED;
        spec[n].width = tag_w;
        spec[n].gap_after = 0;
        cell[n].text = it->tag;
        cell[n++].align = DK_ALIGN_RIGHT;
    }
    view.glyph = it->mark;
    view.count = n;
    view.spec = spec;
    view.cell = cell;
    dk_column_row_draw(c, &view, 0, 0, &style->row);
}

/**
 * Advances the scrolling of the cursor item's name (only a style whose block scrolls) by the block clock time since the last call. The caller owns `state`; it starts again by itself when the cursor
 * moves to another name.
 * @param c the list's box; NULL does nothing
 * @param view what the list shows; NULL does nothing
 * @param state the scroll state; NULL does nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_browser_list_advance(const dk_canvas *c, const dk_browser_view *view,
                                           dk_scroll_text *state,
                                           const dk_browser_list_style *style)
{
    dk_browser_list_style stock;
    dk_sub_canvas list, bar, block;
    uint32_t cursor;
    if (!c || !view || !view->items || view->count == 0)
        return;
    if (!style) {
        stock = dk_browser_list_style_stock();
        style = &stock;
    }
    dk_layout_list_area_w(c, style->scrollbar.width, &list, &bar);
    block = dk_canvas_sub(&list.canvas, style->block_x, style->block_y,
                          (int32_t)list.canvas.width - style->block_x, style->block_h);
    cursor = view->cursor < view->count ? view->cursor : view->count - 1;
    dk_selection_block_advance(&block.canvas, view->items[cursor].name, state, &style->block);
}

/**
 * Draws a browser list in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param view what the list shows; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_browser_list_draw(const dk_canvas *c, const dk_browser_view *view,
                                        const dk_browser_list_style *style)
{
    dk_browser_list_style stock;
    dk_sub_canvas list, bar, block;
    dk_browser_window win;
    const char *lefts[DK_BROWSER_ROWS_MAX], *tags[DK_BROWSER_ROWS_MAX];
    uint32_t above_fit, below_fit, k, n = 0;
    int32_t text_h, left_w, tag_w;
    if (!c || !view || !c->fill_rect || !c->text || c->width < 1)
        return;
    if (!style) {
        stock = dk_browser_list_style_stock();
        style = &stock;
    }
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_layout_list_area_w(c, style->scrollbar.width, &list, &bar);
    if (view->count == 0 || !view->items) {
        if (view->empty && c->text_width)
            c->text(c, ((int32_t)list.canvas.width - c->text_width(c, view->empty)) / 2,
                    ((int32_t)c->height - 6) / 2, view->empty);
        return;
    }
    text_h = c->text_height_in ? c->text_height_in(c, DK_FONT_SMALL) : 6;
    above_fit = dk_layout_browser_above_fit(style->above_y, style->row.pitch, text_h);
    below_fit = dk_layout_browser_below_fit(style->below_y, style->row.pitch, (int32_t)c->height);
    win = dk_layout_browser_window(view->count, view->cursor, above_fit, below_fit);
    /* the rows that fit, not the rows drawn: the stock's thumb keeps its size at every cursor (finding 210 section 3) */
    dk_scrollbar_draw(&bar.canvas, win.cursor, above_fit + 1 + below_fit, view->count,
                      &style->scrollbar);
    /* the bank and slot column and the tag column are as wide as the widest of the rows shown, so the names line up */
    for (k = 1; k <= win.above && n < DK_BROWSER_ROWS_MAX; k++) {
        lefts[n] =
            dk_browser_list_column(view->items[win.cursor - k].left, &view->items[win.cursor - k]);
        tags[n++] =
            dk_browser_list_column(view->items[win.cursor - k].tag, &view->items[win.cursor - k]);
    }
    for (k = 1; k <= win.below && n < DK_BROWSER_ROWS_MAX; k++) {
        lefts[n] =
            dk_browser_list_column(view->items[win.cursor + k].left, &view->items[win.cursor + k]);
        tags[n++] =
            dk_browser_list_column(view->items[win.cursor + k].tag, &view->items[win.cursor + k]);
    }
    left_w = dk_layout_widest_text(&list.canvas, lefts, n);
    tag_w = dk_layout_widest_text(&list.canvas, tags, n);
    for (k = 1; k <= win.above && k <= DK_BROWSER_ROWS_MAX; k++) {
        dk_sub_canvas row =
            dk_canvas_sub(&list.canvas, 0, style->above_y - (int32_t)(k - 1) * style->row.pitch,
                          (int32_t)list.canvas.width, style->row.height);
        dk_browser_list_row(&row.canvas, &view->items[win.cursor - k], left_w, tag_w, style);
    }
    for (k = 1; k <= win.below && k <= DK_BROWSER_ROWS_MAX; k++) {
        dk_sub_canvas row =
            dk_canvas_sub(&list.canvas, 0, style->below_y + (int32_t)(k - 1) * style->row.pitch,
                          (int32_t)list.canvas.width, style->row.height);
        dk_browser_list_row(&row.canvas, &view->items[win.cursor + k], left_w, tag_w, style);
    }
    block = dk_canvas_sub(&list.canvas, style->block_x, style->block_y,
                          (int32_t)list.canvas.width - style->block_x, style->block_h);
    dk_selection_block_draw(&block.canvas, view->items[win.cursor].left,
                            view->items[win.cursor].right, view->items[win.cursor].name,
                            view->scroll, &style->block);
}
#endif
