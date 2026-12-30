/**
 * @file dk/ui/components/detail_list.h
 * The detail list shows the item at the cursor as an opened row with more information, and the next items as one-line rows below it.
 *
 * Use it for a list of items with a name and a value or keys, when the user needs more about the chosen item.
 * The heading above the list names the group of the item at the cursor. The items are an array, or a function that builds one item at a time.
 * A group of items can start with a header item, which shows as a heading in the list.
 *
 * The list does not read keys. The cursor is the list behaviour of the focus: add a list with `dk_focus_add_list`, and give the focus the rows of `dk_detail_list_rows`.
 * In `draw`, set `view.cursor` from `dk_focus_list_selected`, draw, and give the result to `dk_focus_list_shown`.
 *
 * `dk_detail_list_names_draw` shows only the names of the items, for the column beside a side panel that narrows the list.
 *
 * Limits: the opened row is always at the top. The list shows no item above the cursor. It fills a box of 128 columns and 64 rows.
 */
#ifndef DK_UI_COMPONENTS_DETAIL_LIST_H
#define DK_UI_COMPONENTS_DETAIL_LIST_H
/* For maintainers: digikit's own look, shared by MIDI mappings and the shortcut manager. The behaviour is `ListCursor` over `Rows`, as for the browser list.
   The draw is runtime/apps/ui-components/src/detail_list.c, compiled into whoever uses it; the scroll bar and the boxes are imports of the system package. */
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/browser_list.h>
#include <dk/ui/components/page_dots.h>
#include <dk/ui/components/detail_row.h>
#include <dk/ui/components/title_bar.h>
#include <dk/ui/metrics/detail_list.h>

/** One item of a detail list. All members zero is an item without texts. The list does not keep the texts. */
typedef struct dk_detail_list_item {
    const char *name;  /**< the name */
    const char *value; /**< the text at the right of a one-line row; NULL to show `keys` there */
    dk_key_combo
        keys; /**< the keys at the right of a one-line row, when `value` is NULL; a press count of 0 for none */
    const char *left;  /**< the top left text of the opened row; NULL shows `value`, or `keys` */
    const char *right; /**< the top right text of the opened row; NULL for none */
    const char *state; /**< the state line of the opened row; NULL for none */
    int32_t alert;     /**< not 0: a "!" shows before the value in a one-line row */
    int32_t
        header; /**< not 0: a group heading, not an item; only `name` shows. The cursor must not be on it */
} dk_detail_list_item;

/** What a detail list shows. All members zero is an empty list. The calls keep no pointer to it or to your items. */
typedef struct dk_detail_list_view {
    const dk_detail_list_item *items; /**< an array of `count` items; not used when `item` is set */
    uint32_t count;                   /**< the number of rows, headings included */
    uint32_t
        cursor; /**< the row that is opened, from 0. A value past the last row, or the row of a heading, opens the last item before it */
    uint32_t
        item_count; /**< the number of items, headings not counted, for the scroll bar. 0: the list uses `count` and `cursor`, which is right for a list without headings */
    uint32_t
        item_position; /**< the position of the opened item among the items, from 0, for the scroll bar; used when `item_count` is not 0 */
    void *arg;         /**< given to `item` */
    void (*item)(
        void *arg, uint32_t index,
        dk_detail_list_item *
            out); /**< your function that builds row `index` into `out`, which is zero at the start, or NULL to use `items`.
                                                   The list asks only for the rows that it shows. The texts must stay valid until the next call of the function */
    const char *group;    /**< the heading: the group of the item at the cursor, or a note */
    int32_t narrowed;     /**< not 0: the list holds only the group `group`; the heading says so */
    const dk_glyph *icon; /**< a glyph before the heading; NULL for none */
    dk_paging
        steps; /**< the steps of a task at the right of the heading: `page` is the present step from 0; `pages` 0 for none */
    int32_t
        signal; /**< not 0: a message came in for the item at the cursor; a small square shows it */
    const char *hint; /**< one word behind an arrow, over the bottom rows; NULL for none */
    const dk_scroll_text *
        scroll; /**< your scroll state for a long name, which `dk_detail_list_advance` moves; NULL draws the name from its start */
    uint32_t
        device; /**< the device number, from `dk_module_ctx_device`; the names of the keys depend on it */
} dk_detail_list_view;

/**
 * Clears the box `c` and draws a detail list in it: the heading, the opened row and the next rows. When the items do not fit, it also draws a scroll bar.
 * @param c the box, 128 columns and 64 rows; NULL or a canvas without the calls that the list needs draws nothing
 * @param view what the list shows; NULL draws nothing
 * @return the number of items that the box holds, also when the list is shorter. Give it to `dk_focus_list_shown`. 0 for an empty list or when nothing is drawn
 */
uint32_t dk_detail_list_draw(const dk_canvas *c, const dk_detail_list_view *view);

/**
 * Moves a long name in the opened row for the time since the last call. Use the same box and view as for the draw.
 * @param c the box of the list; NULL does nothing
 * @param view what the list shows; NULL does nothing
 * @param state your scroll state; NULL does nothing. Set `view->scroll` to it so that the draw uses it
 */
void dk_detail_list_advance(const dk_canvas *c, const dk_detail_list_view *view,
                            dk_scroll_text *state);

/**
 * Returns the rows of a detail list for the calls of a focus (`dk_focus_list_selected`, `dk_focus_route`). A header item is a row on which the cursor does not stop.
 * @param view what the list shows; it must stay valid while you use the result; not NULL
 * @return the rows
 */
dk_browser_view dk_detail_list_rows(const dk_detail_list_view *view);

/**
 * Draws the heading and only the names of the items, in the box `c`: the column beside a side panel. It does not clear the box.
 * The name at `view->cursor` and the heading scroll with `view->scroll`.
 * @param c the box; NULL or a canvas without a `text` call draws nothing
 * @param view what the column shows; NULL draws nothing
 */
void dk_detail_list_names_draw(const dk_canvas *c, const dk_detail_list_view *view);
#endif
