/* <dk/ui/components/browser_list.h>: the stock preset browser's list (finding 210 [D]), filling the box it is given (the stock: the screen under the title bar): the cursor item as one tall inverted block
   (<dk/ui/components/selection_block.h>) that never moves, compact one-line rows above and below it at pitch 6 (the items before and after the cursor, as many as the box holds; near an end of the list the
   rows on that side stay blank), and the scroll bar (<dk/ui/components/scrollbar.h>) at the right edge when there are more items than the one block. An item has two texts for the top line, `left` and
   `right` (either may be NULL: the stock has bank and slot, and the category) and a `name`; a compact row shows `left`, a space and `name`. An empty list draws `empty` centred. Which rows show is
   `dk_layout_browser_window` (<dk/ui/layout/browser_window.h>). The title bar and the panel tab are the screen's, drawn by their components. The compact rows are rows of aligned columns (<dk/ui/components/column_row.h>: the bank and slot measured over the rows shown, a gap, the name), the same piece as the block's top line.

   The drawing lives once in the system package (runtime/apps/ui-components/src/browser_list.c) and a module reaches it through the imports declared below (`dk_browser_list_draw`, `dk_browser_list_advance`: a module that
   calls one carries the runtime version that serves it, the `since` of its import, and an older runtime refuses it at load); the host stories and the host tests compile the same C file. This header keeps the item,
   the view, the style, the metrics and the constructors. The view and the style start with their `size`, written by their constructors (`dk_browser_view_make`, `dk_browser_list_style_stock`) and read once per
   draw call, as the parameter row's style is (a smaller struct is an older module: the fields it lacks read as stock; one below the first version is refused loudly and nothing is drawn). The items are an array
   whose stride is the view's `item_size`, so an item may grow too. Flashed code never includes it (tools/nx/layercheck/flashed-components.mjs). */
#ifndef DK_UI_COMPONENTS_BROWSER_LIST_H
#define DK_UI_COMPONENTS_BROWSER_LIST_H
#include <stddef.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_block.h>
#include <dk/ui/layout/browser_window.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/controls/focus.h>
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

/** What a browser list shows. Make it with `dk_browser_view_make`, which writes the sizes; then set the fields below it.
 *
 * The rows come from one of two sources. A short list gives an array: `items`, `count` rows. A long list, or a list whose rows are costly to build, gives a row function: `item` and `arg`, with `count` the
 * number of rows in all. The draw then calls `item` for the rows it shows and no others, so the module builds a few rows each frame and not all of them. `item` ignores `items`. Both are read on every call
 * and none is kept (immediate mode).
 *
 * Rules for the row function:
 * - It answers every index from 0 to `count` - 1. The list can ask for any of them in a call.
 * - It answers for the row the cursor is about to move to. Before the cursor moves, the list asks for that row, to learn if it is a header (`header`). Only a row that is not a header can be selected.
 * - It builds the row in the item it gets. That item has the size of the package's `dk_browser_item`. The module's header is never newer than the package, because the import is bound from its `since`
 *   floor. So the item is at least as large as the module's own struct, and the module writes only the fields it knows. The other fields stay zero.
 * - It keeps no state that the order of the calls changes: the list can ask for the same row twice, and in any order. */
typedef struct dk_browser_view {
    uint32_t
        size; /**< bytes of this struct in the header the module was built with, written by `dk_browser_view_make` */
    uint32_t
        item_size; /**< bytes of a `dk_browser_item` in that header: the stride of `items`, written by `dk_browser_view_make` */
    const dk_browser_item
        *items; /**< the array source: `count` items; unused when `item` is set or `count` is 0 */
    uint32_t count; /**< the rows in all, for either source */
    uint32_t
        cursor; /**< the row in the block; past the last row it clamps to it (a list of a focus has its own cursor: see `dk_focus_list_draw`) */
    const char *empty; /**< the text of an empty list, centred; NULL for none */
    const dk_scroll_text *
        scroll; /**< the scroll state of the block's name (the caller's; see `dk_browser_list_advance`); NULL draws it from its start */
    void *arg;  /**< the row function's argument */
    void (*item)(
        void *arg, uint32_t index,
        dk_browser_item *
            out); /**< the row function: fills `out` with row `index`, below `count`. `out` starts zeroed (use `dk_browser_item_make` for a whole row). The text stays valid until the function is called again, so one buffer serves every row. NULL for the array source */
} dk_browser_view;

/** The size of the first version of `dk_browser_view` and `dk_browser_item`: the least a view may say it has, and the least stride an item array may have. */
enum {
    DK_BROWSER_VIEW_SIZE_V1 =
        offsetof(dk_browser_view, item) + sizeof(void (*)(void *, uint32_t, dk_browser_item *)),
    DK_BROWSER_ITEM_SIZE_V1 = offsetof(dk_browser_item, header) + sizeof(int32_t)
};

/**
 * The one constructor of a browser view: the sizes of this header, the array source `items` with `count` rows, the cursor on the first row, no empty text, no scroll state and no row function. Set `cursor`,
 * `empty` and `scroll` after it. To use a row function, set `item` and `arg` after it (and `count` to the rows in all).
 * @param items the items; NULL when `count` is 0 or the view has a row function
 * @param count the number of rows
 * @return the view
 */
static inline dk_browser_view dk_browser_view_make(const dk_browser_item *items, uint32_t count)
{
    dk_browser_view v;
    v.size = (uint32_t)sizeof(dk_browser_view);
    v.item_size = (uint32_t)sizeof(dk_browser_item);
    v.items = items;
    v.count = count;
    v.cursor = 0;
    v.empty = 0;
    v.scroll = 0;
    v.arg = 0;
    v.item = 0;
    return v;
}

/** The measurements of a browser list. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_browser_list_style {
    uint32_t size;   /**< bytes of this struct, written by `dk_browser_list_style_stock` */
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

/** The size of the first version of `dk_browser_list_style`: the least `size` a style may have. The nested styles are frozen while this is the only version (a build check in the package's C). */
enum { DK_BROWSER_LIST_STYLE_SIZE_V1 = 108 };

/**
 * The stock style (finding 210, <dk/ui/metrics/browser_list.h>).
 * @return the measurements
 */
static inline dk_browser_list_style dk_browser_list_style_stock(void)
{
    dk_browser_list_style s;
    s.size = (uint32_t)sizeof(dk_browser_list_style);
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

/**
 * The style of the plain list, the second look of the browser list (the stock sample browser, finding 234 [D]): the stock measurements with compact rows of pitch 8 and no tall block. Only the row
 * style and the scroll bar are read by `dk_focus_list_draw_plain`. A NULL style of that draw means this one.
 * @return the measurements
 */
static inline dk_browser_list_style dk_browser_list_style_plain(void)
{
    dk_browser_list_style s = dk_browser_list_style_stock();
    s.row = dk_selection_row_style_stock_compact();
    s.scrollbar.when_fits =
        0; /* the stock bar shows only when the folder has more rows than the box holds */
    return s;
}

enum { DK_BROWSER_ROWS_MAX = 16 /* the compact rows one list draws, the most */ };

/**
 * Advances the scrolling of the cursor item's name (only a style whose block scrolls) by the block clock time since the last call. The caller owns `state`; it starts again by itself when the cursor
 * moves to another name. An import of the system package.
 * @param c the list's box; NULL does nothing
 * @param view what the list shows; NULL does nothing
 * @param state the scroll state; NULL does nothing
 * @param style the measurements, made by `dk_browser_list_style_stock`; NULL for the stock style
 */
void dk_browser_list_advance(const dk_canvas *c, const dk_browser_view *view, dk_scroll_text *state,
                             const dk_browser_list_style *style);

/**
 * Draws a browser list in `c`, which is its box. An import of the system package.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param view what the list shows, made by `dk_browser_view_make`; NULL draws nothing
 * @param style the measurements, made by `dk_browser_list_style_stock`; NULL for the stock style
 * @return the rows the box holds (the rows above the block, the block and the rows below it that fit; the scroll bar's page), or 0 when nothing was drawn
 */
uint32_t dk_browser_list_draw(const dk_canvas *c, const dk_browser_view *view,
                              const dk_browser_list_style *style);

/**
 * Draws the list that a focus serves (`dk_focus_add_list`) in `c`. The cursor is the focus's: the draw reads it, so the module sets no `cursor`. The draw tells the focus how many rows the box holds, and
 * a FUNC move steps by that number. Call it in `draw`. An import of the system package.
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param list the component `dk_focus_add_list` returned
 * @param rows the rows now, made by `dk_browser_view_make`; its `cursor` is ignored
 * @param style the measurements, made by `dk_browser_list_style_stock`; NULL for the stock style
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_list_draw(const dk_canvas *c, dk_focus *focus, dk_component list,
                            const dk_browser_view *rows, const dk_browser_list_style *style);

/**
 * Draws the list that a focus serves as plain rows in `c`, the look of the stock sample browser (finding 234 [D]): compact rows at pitch 8, the cursor row inverted, each row `left`, the name and `right`
 * (kept at the right edge) in aligned columns with the item's `mark` before them, and the scroll bar at the right edge when there are more rows than the box holds. The window follows the cursor: the
 * rows scroll by one at the edge of the box, and a FUNC move steps by the rows the box holds (the draw tells the focus). The cursor, the window and the knob are the focus's, as in `dk_focus_list_draw`.
 * An empty list draws `rows->empty` centred. The title and the folder bar are the screen's (`dk_title_bar_draw`). An import of the system package.
 * @param c the box; NULL draws nothing
 * @param focus the view's focus
 * @param list the component `dk_focus_add_list` returned
 * @param rows the rows now, made by `dk_browser_view_make`; its `cursor` is ignored
 * @param style the measurements, made by `dk_browser_list_style_plain`; NULL for the plain style
 * @return the rows the box holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_list_draw_plain(const dk_canvas *c, dk_focus *focus, dk_component list,
                                  const dk_browser_view *rows, const dk_browser_list_style *style);
#endif
