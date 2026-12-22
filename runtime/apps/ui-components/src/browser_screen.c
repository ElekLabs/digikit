/* The MODULES browser's screen (browser_screen.h). */
#include <dk/ui/screens/browser_screen.h>

browser_screen_rows browser_screen_draw(const dk_canvas *c, const browser_screen *s)
{
    const dk_browser_list_style style = dk_browser_list_style_checks();
    const dk_search_bar_style filter = dk_search_bar_style_filter();
    const dk_search_bar_style *bar_style = s->bar_style ? s->bar_style : &filter;
    const int32_t sizes[2] = {DK_STRIP_TITLE_H, 0};
    dk_sub_canvas part[2], list;
    browser_screen_rows rows = {0, 0};
    dk_browser_view view = s->list;
    view.scroll = s->scroll;
    dk_layout_rows_sized(c, 2, 0, sizes, part);
    list = dk_layout_inset(&part[1].canvas, s->left ? DK_PANEL_MAIN_X_WITH_LEFT : 0, 0,
                           s->right ? DK_PANEL_MAIN_X_WITH_LEFT : 0, s->bar ? DK_SEARCH_BAR_H : 0);
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    dk_browser_list_advance(&list.canvas, &view, s->scroll, &style);
    dk_title_bar_draw(&part[0].canvas, "MODULES", 0);
    rows.list = dk_browser_list_draw(&list.canvas, &view, &style);
    /* an edge tab is part of the list's layer and the bar covers it at the foot, as the approved look has it; an open panel is an overlay over everything */
    if (s->left && !s->left->open)
        dk_side_panel_draw(c, s->left, 0);
    if (s->right && !s->right->open)
        dk_side_panel_draw(c, s->right, 0);
    if (s->bar) {
        dk_sub_canvas foot =
            dk_layout_place(c, (int32_t)c->width, DK_SEARCH_BAR_H, DK_ALIGN_LEFT, DK_ALIGN_BOTTOM);
        dk_search_bar_advance(&foot.canvas, s->bar, s->bar_scroll, bar_style);
        dk_search_bar_draw_scrolling(&foot.canvas, s->bar, s->bar_scroll, bar_style);
    }
    if (s->left && s->left->open)
        rows.panel = dk_side_panel_draw(c, s->left, 0);
    if (s->right && s->right->open)
        rows.panel = dk_side_panel_draw(c, s->right, 0);
    return rows;
}
