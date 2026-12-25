/**
 * @file dk/ui/components/side_panel.h
 * A side panel is a narrow menu at the left or right edge of a list. It covers a part of the list.
 *
 * Use it for a list with options such as view, sort and filter. Give `dk_side_panel_draw` the box of the list and what the panel shows. An open panel shows its items; a closed panel shows only a small tab at the edge.
 *
 * The call only draws. You keep the open panel, the cursor and the first row, for example with `SidePanel` and `ListCursor` of the dkcontrols crate.
 */
#ifndef DK_UI_COMPONENTS_SIDE_PANEL_H
#define DK_UI_COMPONENTS_SIDE_PANEL_H
/* For maintainers: the stock side panels are finding 207 section 1. The drawing is in runtime/apps/ui-components/src/side_panel.c, in the system package. */
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/side_panel.h>

/** The edge of the list box where the panel stands. */
typedef enum dk_panel_side {
    DK_PANEL_SIDE_LEFT = 0, /**< the left edge */
    DK_PANEL_SIDE_RIGHT = 1 /**< the right edge */
} dk_panel_side;

/** What a panel shows. */
typedef struct dk_side_panel_view {
    dk_panel_side side;       /**< the edge where the panel stands */
    int32_t open;             /**< not 0: the panel with its items; 0: only its tab */
    const char *const *items; /**< the texts of the items; not used by a closed panel */
    uint32_t count;           /**< the number of items */
    const uint8_t *
        checked; /**< NULL for usual rows; else one flag for each item, and the rows are check list rows */
    uint32_t
        first; /**< the first visible item; a value after the last page counts as the last page. A panel that shows all items starts at 0 */
    uint32_t selected; /**< the selected item; no row is inverted when it is not visible */
} dk_side_panel_view;

/** The smallest `size` that a `dk_side_panel_style` can have. It never changes. */
enum { DK_SIDE_PANEL_STYLE_SIZE_V1 = 80 };

/** The measurements of a side panel. Get the stock values with `dk_side_panel_style_stock`, change the fields that you need, and give the struct to `dk_side_panel_draw`. */
typedef struct dk_side_panel_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_side_panel_style_stock` sets it; do not change it */
    int32_t left_w;  /**< the width of a left panel */
    int32_t right_w; /**< the width of a right panel */
    int32_t gap;     /**< the clear columns at the inner edge of the panel; the line is in them */
    int32_t sep; /**< which of the clear columns has the line; 0 is the column next to the panel */
    int32_t text_trim; /**< the text of an item is cut to the width of the row less this value */
    dk_selection_row_style row;   /**< the style of the item rows */
    dk_scrollbar_style scrollbar; /**< the style of the scroll bar */
} dk_side_panel_style;

/**
 * Returns the style of the stock side panel: 44 columns at the left or 61 at the right.
 * @return the style
 */
static inline dk_side_panel_style dk_side_panel_style_stock(void)
{
    dk_side_panel_style s;
    s.size = (uint32_t)sizeof(dk_side_panel_style);
    s.left_w = DK_PANEL_LEFT_W;
    s.right_w = DK_PANEL_RIGHT_W;
    s.gap = DK_PANEL_GAP;
    s.sep = DK_PANEL_SEP;
    s.text_trim = DK_PANEL_TEXT_TRIM;
    s.row = dk_selection_row_style_stock_compact();
    s.scrollbar = dk_scrollbar_style_stock();
    return s;
}

/**
 * Draws a side panel in `c`, the box of the list that it covers. A scroll bar shows when there are more items than rows.
 * @param c the box of the list; the call draws nothing when `c` is NULL, is empty or has no `fill_rect` or `text` call. Without `invert_rect` it draws no item rows
 * @param view what the panel shows; NULL draws nothing
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @return the number of item rows of an open panel, for the page size of your cursor. 0 for a closed panel, or when nothing was drawn
 * @since runtime 0.20.4
 */
uint32_t dk_side_panel_draw(const dk_canvas *c, const dk_side_panel_view *view,
                            const dk_side_panel_style *style);
#endif
