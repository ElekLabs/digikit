/**
 * @file dk/ui/components/browser_list.h
 * The browser list shows the item at the cursor in a large block, like the stock preset browser.
 *
 * Use it to let the user select one item from a long list. You give the box, usually the screen below the title bar, and the items. The items are an array, or a function that builds one item at a time.
 * The block does not move. The items before and after the cursor show in one-line rows above and below it. Near the start or the end of the list, rows stay empty.
 *
 * Limits: the list shows at most 16 rows above the block and 16 rows below it. It does not read keys: set `cursor` yourself, or use a focus (`dk_focus_add_list`). It does not draw the title bar.
 */
#ifndef DK_UI_COMPONENTS_BROWSER_LIST_H
#define DK_UI_COMPONENTS_BROWSER_LIST_H
/* For maintainers: the layout is the stock preset browser's (finding 210). The draw is runtime/apps/ui-components/src/browser_list.c, in the system package; the host stories and tests compile it too.
   The view and the style start with `size`, so a module built with a smaller struct gets the stock values for the fields it lacks; `items` is read at the stride `item_size`.
   The row function gets an item of the package's size, which is at least the module's (the imports have a `since` floor). Flashed code never includes this header (tools/nx/layercheck/flashed-components.mjs). */
#include <stddef.h>
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/column_row.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_block.h>
#include <dk/ui/layout/browser_window.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/browser_list.h>

/** One item of a browser list. Make it with `dk_browser_item_make` or `dk_browser_item_header`. If you set the members one by one, set the struct to zero first: a `header` that is not 0 makes the row a header.
    The list does not keep the texts. */
typedef struct dk_browser_item {
    const char *
        left; /**< the left text of the top line of the block (the stock browser shows bank and slot). A one-line row shows it before the name. NULL for none */
    const char *name; /**< the name */
    const char *
        right; /**< the right text of the top line of the block (the stock browser shows the category); one-line rows do not show it; NULL for none */
    const dk_glyph *
        mark; /**< a glyph before the name in a one-line row, for example a check mark; NULL for none */
    const char *tag; /**< a short text at the right edge of a one-line row; NULL for none */
    int32_t
        header; /**< not 0: a group header, not an item; its row shows only `name` and a line. A focus never puts the cursor on a header. If you set `cursor` yourself, do not put it on a header */
} dk_browser_item;

/**
 * Returns an item with these texts and this mark, and `header` 0.
 * @param left the left text of the top line; a one-line row shows it before the name; NULL for none
 * @param name the name
 * @param right the right text of the top line; NULL for none
 * @param mark the glyph before the name in a one-line row; NULL for none
 * @param tag the text at the right edge of a one-line row; NULL for none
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
 * Returns a group header. Its other members are zero.
 * @param name the name of the group
 * @return the header
 */
static inline dk_browser_item dk_browser_item_header(const char *name)
{
    dk_browser_item it = {0};
    it.name = name;
    it.header = 1;
    return it;
}

/** What a browser list shows. Make it with `dk_browser_view_make`, then set the other members that you need. Each call reads the view again and keeps no pointer to it or to your items.
 *  The rows come from the array `items`, or, when `item` is set, from your function. */
typedef struct dk_browser_view {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_browser_view_make` sets it; do not change it */
    uint32_t
        item_size; /**< the size of one `dk_browser_item` in bytes; `dk_browser_view_make` sets it; do not change it */
    const dk_browser_item *items; /**< an array of `count` items; not used when `item` is set */
    uint32_t count;               /**< the number of rows */
    uint32_t
        cursor; /**< the row in the block, from 0; a value past the last row shows the last row. `dk_focus_list_draw` does not use it */
    const char *empty; /**< the text of an empty list, drawn in the centre; NULL for none */
    const dk_scroll_text *
        scroll; /**< your scroll state for the name in the block, which `dk_browser_list_advance` moves; NULL draws the name from its start */
    void *arg;  /**< given to `item` */
    void (*item)(
        void *arg, uint32_t index,
        dk_browser_item *
            out); /**< your function that builds row `index` (below `count`) into `out`, or NULL to use `items`. The list asks only for the rows that it needs, in any order, and can ask for one row again.
             `out` is zero at the start: set the members that you need, or assign `dk_browser_item_make` to it. The texts must stay valid until the next call of the function, so one buffer is enough */
} dk_browser_view;

/** The size of the first version of `dk_browser_view` and `dk_browser_item`: the least a view may say it has, and the least stride an item array may have. */
enum {
    DK_BROWSER_VIEW_SIZE_V1 =
        offsetof(dk_browser_view, item) + sizeof(void (*)(void *, uint32_t, dk_browser_item *)),
    DK_BROWSER_ITEM_SIZE_V1 = offsetof(dk_browser_item, header) + sizeof(int32_t)
};

/**
 * Returns a view of an array of items. The cursor is 0. `empty`, `scroll`, `arg` and `item` are NULL.
 * To use your own row function, set `item` and `arg`, and set `count` to the number of rows.
 * @param items the array; NULL when `count` is 0 or when you use a row function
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

/** The measurements of a browser list. Get the stock values with `dk_browser_list_style_stock`, change the fields that you need, and give the struct to the list calls. */
typedef struct dk_browser_list_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_browser_list_style_stock` sets it; do not change it */
    int32_t block_y; /**< the top row of the block in the box */
    int32_t block_h; /**< the number of rows of the block */
    int32_t block_x; /**< the left column of the block */
    int32_t above_y; /**< the top row of the one-line row directly above the block */
    int32_t below_y; /**< the top row of the one-line row directly below the block */
    int32_t gap;     /**< the pixels between the left text and the name in a one-line row */
    int32_t
        row_left; /**< not 0: a one-line row shows `left` before the name, as the stock browser does; 0: only the block shows `left` */
    int32_t tag_gap; /**< the pixels between the name and the tag in a one-line row */
    dk_selection_row_style
        row; /**< the style of the one-line rows: `pitch` is the distance from one row to the next, `height` is the height of one row */
    dk_selection_block_style block; /**< the style of the block */
    dk_scrollbar_style scrollbar;   /**< the style of the scroll bar */
} dk_browser_list_style;

/** The size of the first version of `dk_browser_list_style`: the least `size` a style may have. The nested styles are frozen while this is the only version (a build check in the package's C). */
enum { DK_BROWSER_LIST_STYLE_SIZE_V1 = 108 };

/**
 * Returns the style of the stock preset browser. The list draws the scroll bar when it has one item or more.
 * @return the style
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
 * Returns a style for a list with check marks. A one-line row shows the mark, the name and the tag, but not `left`. The name in the block scrolls when it does not fit, if you set `view->scroll` and call `dk_browser_list_advance`.
 * @return the style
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

enum { DK_BROWSER_ROWS_MAX = 16 /**< the most one-line rows on each side of the block */ };

/**
 * Moves the scrolling name in the block by the time since the last call. It has an effect only with a style whose block scrolls, such as `dk_browser_list_style_checks`.
 * Use the same box, view and style as for the draw. The call uses `view->cursor`: for a list of a focus, set it from `dk_focus_list_selected` first.
 * @param c the box of the list; NULL does nothing
 * @param view what the list shows; NULL does nothing
 * @param state your scroll state, which starts again when the name changes; NULL does nothing. Set `view->scroll` to it so that the draw uses it
 * @param style the measurements; NULL for the stock style
 * @since runtime 0.20.4
 */
void dk_browser_list_advance(const dk_canvas *c, const dk_browser_view *view, dk_scroll_text *state,
                             const dk_browser_list_style *style);

/**
 * Clears the box `c` and draws a browser list in it.
 * A view or style whose `size` is too small, or an `item_size` that is too small, logs a warning, and the call draws nothing.
 * @param c the box; NULL or a canvas without `fill_rect` and `text` calls draws nothing
 * @param view what the list shows, from `dk_browser_view_make`; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 * @return the number of rows that the box holds (above the block, the block and below it), also when the list is shorter. 0 for an empty list or when nothing is drawn
 * @since runtime 0.20.4
 */
uint32_t dk_browser_list_draw(const dk_canvas *c, const dk_browser_view *view,
                              const dk_browser_list_style *style);
#endif
