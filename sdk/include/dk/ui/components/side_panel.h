/* <dk/ui/components/side_panel.h>: a side panel of a list, drawn over the list box and covering it (the list is not shifted), as the stock menus draw theirs (finding 207 section 1 [V]). The box is the
   list box (the screen's, 128 wide in the stock); the panel places itself at the box's left or right edge. An OPEN panel clears its columns over the box's full height and the 4 columns past them, draws the
   separator (the second of those) and the tab on it, then its items as compact rows (<dk/ui/components/selection_row.h>, the selected row inverted) at pitch 8, 8 rows, with the scroll bar when
   there are more items than rows; with `checked` the rows are check rows (<dk/ui/components/check_list.h>). An item's text is cut to the row's width less 2 (less 7 with checks), as the stock does. A CLOSED panel
   is its edge tab only (choice: a state of this component, `open` 0, not a component of its own, so one contract covers both): the edge column lit but for the notch, the column beside it clear, the 2 x 5 notch with
   a 1 pixel apex and a 3 pixel base. The tab is the sign that a panel exists; a list without a panel on that side draws nothing. Behaviour (which panel is open, the cursor, the first row) is not here: it lives
   in dkcontrols' SidePanel and ListCursor, and these are their views. */
#ifndef DK_UI_COMPONENTS_SIDE_PANEL_H
#define DK_UI_COMPONENTS_SIDE_PANEL_H
#include <dk/platform/sub_canvas.h>
#include <dk/ui/components/check_list.h>
#include <dk/ui/components/scrollbar.h>
#include <dk/ui/components/selection_row.h>
#include <dk/ui/controls/focus.h>
#include <dk/ui/layout/list_area.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/metrics/side_panel.h>

/** The side of the box a panel is on. */
typedef enum dk_panel_side {
    DK_PANEL_SIDE_LEFT = 0, /**< the left edge of the box */
    DK_PANEL_SIDE_RIGHT = 1 /**< the right edge of the box */
} dk_panel_side;

/** What a panel shows. */
typedef struct dk_side_panel_view {
    dk_panel_side side;       /**< the box edge the panel is on */
    int32_t open;             /**< nonzero: the panel with its items; 0: only its edge tab */
    const char *const *items; /**< the item texts; unused when closed */
    uint32_t count;           /**< the items in all */
    const uint8_t
        *checked;      /**< NULL: plain rows; else one flag per item and the rows are check rows */
    uint32_t first;    /**< the first visible item; past the last page it uses the last one */
    uint32_t selected; /**< the highlighted item; one that is not visible shows no highlight */
} dk_side_panel_view;

/** The size of the first version of `dk_side_panel_style`: the least `size` a style may have. Never changes. */
enum { DK_SIDE_PANEL_STYLE_SIZE_V1 = 80 };

/** The measurements of a panel. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_side_panel_style {
    uint32_t size;   /**< bytes of this struct, written by `dk_side_panel_style_stock` */
    int32_t left_w;  /**< columns of a left panel */
    int32_t right_w; /**< columns of a right panel */
    int32_t gap;     /**< clear columns past the inner edge, the separator among them */
    int32_t sep; /**< the separator's place among them, from the panel's edge (0 is the first) */
    int32_t text_trim;            /**< columns a text's room is shorter than the row */
    dk_selection_row_style row;   /**< the row style of the items */
    dk_scrollbar_style scrollbar; /**< the scroll bar's style */
} dk_side_panel_style;

/**
 * The stock style (finding 207 section 1 [V], <dk/ui/metrics/side_panel.h>): panels 44 and 61 wide, 4 clear columns with the separator second, the compact row style and the stock scroll bar.
 * @return the measurements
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
 * Draws a side panel in `c`, which is the list box it covers. An import of the system package.
 * @param c the list box; NULL or a canvas without the calls draws nothing
 * @param view what the panel shows; NULL draws nothing
 * @param style the measurements, made by `dk_side_panel_style_stock`; NULL for the stock style
 * @return the item rows an open panel holds (the page of its cursor); 0 for a closed panel or when nothing was drawn
 */
uint32_t dk_side_panel_draw(const dk_canvas *c, const dk_side_panel_view *view,
                            const dk_side_panel_style *style);

/**
 * Draws the side panel that a focus serves (`dk_focus_add_panel`), open, over the list box `c`. The cursor and the window are the focus's, so the module keeps none. The draw tells the focus how many rows
 * the panel holds, and a FUNC move steps by that number. Call it in `draw` while the panel has the focus. An import of the system package.
 * @param c the list box; NULL draws nothing
 * @param focus the view's focus
 * @param panel the component `dk_focus_add_panel` returned
 * @param side the box edge the panel is on
 * @param items the item texts: `count` of them (the module's; `dk_focus_panel_show` gave the count to the focus)
 * @param count the items in all
 * @param style the measurements, made by `dk_side_panel_style_stock`; NULL for the stock style
 * @return the item rows the panel holds, or 0 when nothing was drawn
 */
uint32_t dk_focus_panel_draw(const dk_canvas *c, dk_focus *focus, dk_component panel,
                             dk_panel_side side, const char *const *items, uint32_t count,
                             const dk_side_panel_style *style);
#endif
