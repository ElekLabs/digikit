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
#include <dk/ui/layout/list_area.h>
#include <dk/ui/metrics/side_panel.h>

/** The side of the box a panel is on. */
typedef enum dk_panel_side { DK_PANEL_SIDE_LEFT = 0, DK_PANEL_SIDE_RIGHT = 1 } dk_panel_side;

/** What a panel shows. */
typedef struct dk_side_panel_view {
    dk_panel_side side;       /**< the box edge the panel is on */
    int32_t open;             /**< nonzero: the panel with its items; 0: only its edge tab */
    const char *const *items; /**< the item texts; unused when closed */
    uint32_t count;           /**< the items in all */
    const uint8_t
        *checked;      /**< NULL: plain rows; else one flag per item and the rows are check rows */
    uint32_t first;    /**< the first visible item; past the last page it clamps to it */
    uint32_t selected; /**< the highlighted item; one that is not visible shows no highlight */
} dk_side_panel_view;

/** The measurements of a panel. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_side_panel_style {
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
 * Draws the tab of a panel: the 2 x 5 notch cleared (column `at` and the one beside it toward `inward`), a 3 pixel base on column `base_x` and the 1 pixel apex on `apex_x`.
 * @param c the list box, which has the calls
 * @param at the first column of the notch
 * @param inward 1 or -1: the side of `at` of the notch's second column
 * @param base_x the base's column
 * @param apex_x the apex's column
 */
static inline void dk_side_panel_tab(const dk_canvas *c, int32_t at, int32_t inward, int32_t base_x,
                                     int32_t apex_x)
{
    /* centred in the box height: rows 29..33 on the stock 64 rows (finding 207 section 1) */
    int32_t top = ((int32_t)c->height - DK_PANEL_TAB_CLEAR_ROWS) / 2,
            bottom = top + DK_PANEL_TAB_CLEAR_ROWS - 1;
    c->fill_rect(c, at, top, at, bottom, 0);
    c->fill_rect(c, at + inward, top, at + inward, bottom, 0);
    c->fill_rect(c, base_x, top + DK_PANEL_TAB_BASE_ROW, base_x,
                 top + DK_PANEL_TAB_BASE_ROW + DK_PANEL_TAB_BASE_ROWS - 1, 1);
    c->fill_rect(c, apex_x, top + DK_PANEL_TAB_APEX_ROW, apex_x, top + DK_PANEL_TAB_APEX_ROW, 1);
}

/**
 * Draws the panel's text so that it fits: `text` cut by whole characters until it is no wider than `max_px` (the text call takes 32 characters at most).
 * @param c the box
 * @param text the text; NULL draws nothing
 * @param max_px the room in pixels; 0 or less draws nothing
 * @param out room for 33 characters; written: the text that fits
 */
static inline void dk_side_panel_fit(const dk_canvas *c, const char *text, int32_t max_px,
                                     char out[33])
{
    uint32_t n = 0;
    for (const char *p = text; p && *p && n < 32; p++)
        out[n++] = *p;
    out[n] = 0;
    if (max_px < 1)
        n = 0;
    while (n && c->text_width && c->text_width(c, out) > max_px)
        out[--n] = 0;
    out[n] = 0;
}

/**
 * Draws a side panel in `c`, which is the list box it covers.
 * @param c the list box; NULL or a canvas without the calls draws nothing
 * @param view what the panel shows; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_side_panel_draw(const dk_canvas *c, const dk_side_panel_view *view,
                                      const dk_side_panel_style *style)
{
    dk_side_panel_style stock;
    int32_t w, h, pw, x0, bar, rows, in, sep, left;
    dk_sub_canvas panel, list, strip;
    uint32_t first, shown;
    if (!c || !view || !c->fill_rect || !c->text || c->width < 1)
        return;
    if (!style) {
        stock = dk_side_panel_style_stock();
        style = &stock;
    }
    w = (int32_t)c->width;
    h = (int32_t)c->height;
    left = view->side == DK_PANEL_SIDE_LEFT;
    if (!view->open) { /* the edge tab */
        int32_t edge = left ? 0 : w - 1, dir = left ? 1 : -1;
        c->fill_rect(c, edge, 0, edge, h - 1, 1);
        c->fill_rect(c, edge + dir, 0, edge + dir, h - 1, 0);
        dk_side_panel_tab(c, edge, dir, edge + dir, edge);
        return;
    }
    pw = left ? style->left_w : style->right_w;
    x0 = left ? 0 : w - pw;
    sep = left ? pw + style->sep : x0 - 1 - style->sep;
    if (left)
        c->fill_rect(c, 0, 0, pw + style->gap - 1, h - 1, 0);
    else
        c->fill_rect(c, x0 - style->gap, 0, w - 1, h - 1, 0);
    c->fill_rect(c, sep, 0, sep, h - 1, 1);
    dk_side_panel_tab(c, sep, left ? 1 : -1, sep, sep + (left ? 1 : -1));
    rows = style->row.pitch > 0 ? h / style->row.pitch : 0;
    bar = view->count > (uint32_t)rows;
    panel = dk_canvas_sub(c, x0, 0, pw, h);
    list = panel;
    if (bar)
        dk_layout_list_area_w(&panel.canvas, style->scrollbar.width, &list, &strip);
    in = (int32_t)list.canvas.width;
    first = view->first;
    if (bar && first > view->count - (uint32_t)rows)
        first = view->count - (uint32_t)rows;
    if (!bar)
        first = 0;
    shown = view->count - first < (uint32_t)rows ? view->count - first : (uint32_t)rows;
    for (uint32_t i = 0; i < shown; i++) {
        dk_sub_canvas row =
            dk_canvas_sub(c, x0, (int32_t)i * style->row.pitch, in, style->row.pitch);
        const char *item = view->items ? view->items[first + i] : 0;
        int32_t room = in - style->text_trim - (view->checked ? DK_CHECK_INDENT : 0);
        char fit[33];
        int sel = first + i == view->selected;
        dk_side_panel_fit(&row.canvas, item, room, fit);
        if (view->checked)
            dk_check_list_draw(&row.canvas, view->checked[first + i], fit, sel, &style->row);
        else
            dk_selection_row_draw(&row.canvas, 0, fit, sel, &style->row);
    }
    if (bar) {
        dk_scrollbar_draw(&strip.canvas, first, (uint32_t)rows, view->count, &style->scrollbar);
    }
}
#endif
