/* core/ui-components: the START and END markers of the waveform (<dk/ui/widgets/range_markers.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/widgets/range_markers.h>

void dk_range_markers_style_stock(dk_range_markers_style *out)
{
    *out = (dk_range_markers_style){(uint32_t)sizeof(dk_range_markers_style),
                                    DK_RANGE_FLAG_W,
                                    DK_RANGE_FLAG_H,
                                    DK_RANGE_WINDOW_W,
                                    DK_RANGE_WINDOW_H,
                                    DK_RANGE_DOT_PITCH,
                                    DK_RANGE_HALO,
                                    DK_RANGE_ARROW_W,
                                    DK_RANGE_ARROW_H};
}

/* Private: a fill clipped to the box [0, w) x [0, h). */
static void fill(const dk_canvas *c, int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color)
{
    if (x0 < 0)
        x0 = 0;
    if (y0 < 0)
        y0 = 0;
    if (x1 > (int32_t)c->width - 1)
        x1 = (int32_t)c->width - 1;
    if (y1 > (int32_t)c->height - 1)
        y1 = (int32_t)c->height - 1;
    if (x0 <= x1 && y0 <= y1)
        c->fill_rect(c, x0, y0, x1, y1, color);
}

/* Private: a flag with its halo. The box is `flag_w` wide with the line's column at its `line` end; the window holds an arrow pointing right (`right`) or left. */
static void flag(const dk_canvas *c, const dk_range_markers_style *s, int32_t x, int32_t y,
                 int hang_left, int right)
{
    int32_t x0 = hang_left ? x - s->flag_w + 1 : x, x1 = x0 + s->flag_w - 1;
    int32_t wx = hang_left ? x0 + 1 : x0 + s->flag_w - s->window_w - 1;
    int32_t wy = y + (s->flag_h - s->window_h) / 2, mid = wy + s->window_h / 2;
    int32_t back = wx + (right ? 1 : 2);
    fill(c, x0 - s->halo, y - s->halo, x1 + s->halo, y + s->flag_h - 1 + s->halo, 0);
    fill(c, x0, y, x1, y + s->flag_h - 1, 1);
    fill(c, wx, wy, wx + s->window_w - 1, wy + s->window_h - 1, 0);
    fill(c, back, mid - 1, back, mid + 1, 1);
    fill(c, back + (right ? 1 : -1), mid, back + (right ? 1 : -1), mid, 1);
}

/* Private: the arrow of a marker outside the window at the box edge `left` or right, its first row `y`, pointing outwards, with its halo. */
static void arrow(const dk_canvas *c, const dk_range_markers_style *s, int left, int32_t y)
{
    int32_t w = (int32_t)c->width, edge = left ? 0 : w - 1;
    int32_t x0 = left ? 0 : w - s->arrow_w, x1 = x0 + s->arrow_w - 1;
    fill(c, x0 - s->halo, y - s->halo, x1 + s->halo, y + s->arrow_h - 1 + s->halo, 0);
    for (int32_t i = 0; i < s->arrow_h; i++) {
        int32_t half = s->arrow_h / 2, d = i < half ? half - i : i - half;
        if (left)
            fill(c, edge + d, y + i, x1, y + i, 1);
        else
            fill(c, x0, y + i, edge - d, y + i, 1);
    }
}

void dk_range_markers_draw(const dk_canvas *c, const dk_range_markers_view *given,
                           const dk_range_markers_style *style)
{
    dk_range_markers_view own = dk_range_markers_view_make();
    const dk_range_markers_view *view = &own;
    dk_range_markers_style stock;
    int32_t h, ax, bx, ytop, ybot;
    int a_in, b_in, a_active;
    if (!c || !given || !c->fill_rect)
        return;
    if (!dk_ui_style_load(&own, sizeof own, given, DK_RANGE_MARKERS_VIEW_SIZE_V1,
                          "range_markers_view"))
        return;
    dk_range_markers_style_stock(&stock);
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_RANGE_MARKERS_STYLE_SIZE_V1,
                                   "range_markers_style"))
        return;
    style = &stock;
    h = (int32_t)c->height;
    if (view->window.columns < 2 || h < 8)
        return;
    ytop = 0;
    ybot = h - 1;
    ax = dk_frame_window_column(&view->window, view->start_frame);
    bx = dk_frame_window_column(&view->window, view->end_frame);
    a_in = dk_frame_window_contains(&view->window, view->start_frame);
    b_in = dk_frame_window_contains(&view->window, view->end_frame);
    a_active = view->active != DK_RANGE_END;
    for (
        int pass = 0; pass < 2;
        pass++) { /* lines: the markers in view, the active one drawn last, solid; the other dotted */
        int is_a = pass == 0 ? !a_active : a_active;
        int in = is_a ? a_in : b_in, active = is_a == a_active;
        int32_t x = is_a ? ax : bx;
        if (!in)
            continue;
        fill(c, x - style->halo, ytop, x + style->halo, ybot, 0);
        if (active) {
            fill(c, x, ytop, x, ybot, 1);
        } else {
            for (int32_t y = ytop; y <= ybot; y += style->dot_pitch)
                fill(c, x, y, x, y, 1);
        }
    }
    if (view->end_frame >= view->start_frame)
        fill(c, ax, ybot, bx, ybot, 1); /* the rail: the selection */
    if (a_in) {
        int hang_left = ax - style->flag_w + 1 >= 0;
        flag(c, style, ax, ytop, hang_left, 1);
    } else {
        arrow(c, style, view->start_frame < view->window.first, ytop);
    }
    if (b_in) {
        int hang_right = bx + style->flag_w - 1 <= (int32_t)view->window.columns - 1;
        flag(c, style, bx, ybot - style->flag_h + 1, !hang_right, 0);
    } else {
        arrow(c, style, view->end_frame < view->window.first, ybot - style->arrow_h + 1);
    }
}
