/* core/ui-components: the START and END markers of the waveform (<dk/ui/widgets/range_markers.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include "ui_components.h"
#include <dk/ui/widgets/range_markers.h>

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

/* PROTOTYPE: the bare triangle, `arrow_w` x `arrow_h`, its base on the line's column, pointing right or left. `halo` rows and columns
   around its shape are cleared first (`clear`), so that it reads on a loud wave. */
static void triangle(const dk_canvas *c, const dk_range_markers_style *s, int32_t x, int32_t y,
                     int right, int clear)
{
    int32_t half = s->arrow_h / 2, pad = clear ? s->halo : 0;
    for (int32_t i = -pad; i < s->arrow_h + pad; i++) {
        /* the reach of row i: 1 at the ends, arrow_w at the middle; a cleared row takes the longest of its neighbours */
        int32_t reach = 0;
        for (int32_t j = i - pad; j <= i + pad; j++) {
            int32_t d = j < half ? half - j : j - half, len = s->arrow_w - d;
            if (j >= 0 && j < s->arrow_h && len > reach)
                reach = len;
        }
        reach += pad;
        if (reach < 1)
            continue;
        if (right)
            fill(c, x - pad, y + i, x + reach - 1, y + i, !clear);
        else
            fill(c, x - reach + 1, y + i, x + pad, y + i, !clear);
    }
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
    int32_t h, ytop, ybot;
    if (!c || !given || !c->fill_rect)
        return;
    if (!dk_ui_style_load(&own, sizeof own, given, DK_RANGE_MARKERS_VIEW_SIZE_V1,
                          "range_markers_view"))
        return;
    stock = dk_range_markers_style_stock();
    if (style && !dk_ui_style_load(&stock, sizeof stock, style, DK_RANGE_MARKERS_STYLE_SIZE_V1,
                                   "range_markers_style"))
        return;
    style = &stock;
    h = (int32_t)c->height;
    if (view->window.columns < 2 || h < 8)
        return;
    ytop = 0;
    ybot = h - 1;
    int32_t cols = (int32_t)view->window.columns;
    int has_loop = view->loop != 0;
    /* the markers in the order of dk_range_mark: START, END, LOOP */
    uint32_t frame[3] = {view->start_frame, view->end_frame,
                         has_loop ? *view->loop : view->start_frame};
    int32_t x[3];
    int in[3];
    for (int m = 0; m < 3; m++) {
        x[m] = dk_frame_window_column(&view->window, frame[m]);
        in[m] =
            dk_frame_window_contains(&view->window, frame[m]) && (m != DK_RANGE_LOOP || has_loop);
    }
    int active = view->active == DK_RANGE_END                ? DK_RANGE_END
                 : view->active == DK_RANGE_LOOP && has_loop ? DK_RANGE_LOOP
                                                             : DK_RANGE_START;
    for (int pass = 0; pass < 4;
         pass++) { /* lines: the active one last, solid; the others dotted */
        int m = pass < 3 ? pass : active;
        if (!in[m] || (pass < 3 && m == active))
            continue;
        fill(c, x[m] - style->halo, ytop, x[m] + style->halo, ybot, 0);
        for (int32_t y = ytop; y <= ybot; y += m == active ? 1 : style->dot_pitch)
            fill(c, x[m], y, x[m], y, 1);
    }
    /* a triangle points into the range; the two at the bottom turn outwards when they would merge, and any at an edge where it would not fit */
    int crossed = view->end_frame < view->start_frame;
    int near = has_loop && x[DK_RANGE_END] - x[DK_RANGE_LOOP] < 2 * style->arrow_w;
    int want[3] = {!crossed, has_loop ? near : crossed, !near};
    int right[3];
    for (int m = 0; m < 3; m++)
        right[m] = want[m] ? x[m] + style->arrow_w <= cols : x[m] - style->arrow_w + 1 < 0;
    /* the top row of each triangle: the bottom ones stand one row above the rail, so they keep their shape */
    int32_t top[3] = {ytop, ybot - style->arrow_h, ybot - style->arrow_h};
    for (int m = 0; m < 3; m++)
        if (in[m]) /* the clear pixels first: the rail goes over them */
            triangle(c, style, x[m], top[m], right[m], 1);
    int from = has_loop ? DK_RANGE_LOOP : DK_RANGE_START;
    if (view->end_frame >= frame[from])
        fill(c, x[from], ybot, x[DK_RANGE_END], ybot, 1); /* the rail: the selection, or the loop */
    for (int m = 0; m < 3; m++) {
        if (in[m])
            triangle(c, style, x[m], top[m], right[m], 0);
        else if (m != DK_RANGE_LOOP || has_loop)
            arrow(c, style, frame[m] < view->window.first,
                  m == DK_RANGE_START ? ytop : ybot - style->arrow_h + 1);
    }
}
