/* <dk/ui/widgets/range_markers.h>: the START and END lines of a range over a frame window, with their flags, the arrows of a marker outside the window and the rail between them. It knows no
   sample: it takes a `dk_frame_window` (<dk/sample/frame_window.h>) and two frames, and draws over what is there in the box it is given, all clear-haloed so they read over a loud waveform.
   A marker is a line over the full height, solid when it is the active one and dotted (the stock slice line) when not, with a flag (START's at the top, hanging left of its line; END's at the
   bottom, hanging right; each flips at the box edge). A marker outside the window is an arrow at that side, pointing outwards, at its flag row. The rail along the bottom joins the markers when END is not before START.
   The caller owns every number; there is no state and no service call. The look is <dk/ui/metrics/range_markers.h>. */
#ifndef DK_UI_WIDGETS_RANGE_MARKERS_H
#define DK_UI_WIDGETS_RANGE_MARKERS_H
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/metrics/range_markers.h>

/** The two markers. */
typedef enum dk_range_mark { DK_RANGE_START = 0, DK_RANGE_END = 1 } dk_range_mark;

/** What the markers show. */
typedef struct dk_range_markers_view {
    dk_frame_window window; /**< the visible frames and the box's columns */
    uint32_t start_frame;   /**< the START marker */
    uint32_t end_frame;     /**< the END marker */
    int32_t
        active; /**< the marker the knob turns, a `dk_range_mark`: its line is solid, the other dotted */
} dk_range_markers_view;

/** The measurements. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_range_markers_style {
    int32_t flag_w, flag_h, window_w, window_h; /**< the flag and its clear window */
    int32_t dot_pitch;                          /**< the inactive marker's dotted line */
    int32_t halo;                               /**< clear pixels round a mark */
    int32_t arrow_w, arrow_h;                   /**< the arrow of an off-screen marker */
} dk_range_markers_style;

/**
 * The stock style (<dk/ui/metrics/range_markers.h>).
 * @return the measurements
 */
static inline dk_range_markers_style dk_range_markers_style_stock(void)
{
    dk_range_markers_style s = {DK_RANGE_FLAG_W,   DK_RANGE_FLAG_H,    DK_RANGE_WINDOW_W,
                                DK_RANGE_WINDOW_H, DK_RANGE_DOT_PITCH, DK_RANGE_HALO,
                                DK_RANGE_ARROW_W,  DK_RANGE_ARROW_H};
    return s;
}

/* Internal: a fill clipped to the box [0, w) x [0, h). */
static inline void dk_range_markers_fill(const dk_canvas *c, int32_t x0, int32_t y0, int32_t x1,
                                         int32_t y1, int32_t color)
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

/* Internal: a flag with its halo. The box is `flag_w` wide with the line's column at its `line` end; the window holds an arrow pointing right (`right`) or left. */
static inline void dk_range_markers_flag(const dk_canvas *c, const dk_range_markers_style *s,
                                         int32_t x, int32_t y, int hang_left, int right)
{
    int32_t x0 = hang_left ? x - s->flag_w + 1 : x, x1 = x0 + s->flag_w - 1;
    int32_t wx = hang_left ? x0 + 1 : x0 + s->flag_w - s->window_w - 1;
    int32_t wy = y + (s->flag_h - s->window_h) / 2, mid = wy + s->window_h / 2;
    int32_t back = wx + (right ? 1 : 2);
    dk_range_markers_fill(c, x0 - s->halo, y - s->halo, x1 + s->halo, y + s->flag_h - 1 + s->halo,
                          0);
    dk_range_markers_fill(c, x0, y, x1, y + s->flag_h - 1, 1);
    dk_range_markers_fill(c, wx, wy, wx + s->window_w - 1, wy + s->window_h - 1, 0);
    dk_range_markers_fill(c, back, mid - 1, back, mid + 1, 1);
    dk_range_markers_fill(c, back + (right ? 1 : -1), mid, back + (right ? 1 : -1), mid, 1);
}

/* Internal: the arrow of a marker outside the window at the box edge `left` or right, its first row `y`, pointing outwards, with its halo. */
static inline void dk_range_markers_arrow(const dk_canvas *c, const dk_range_markers_style *s,
                                          int left, int32_t y)
{
    int32_t w = (int32_t)c->width, edge = left ? 0 : w - 1;
    int32_t x0 = left ? 0 : w - s->arrow_w, x1 = x0 + s->arrow_w - 1;
    dk_range_markers_fill(c, x0 - s->halo, y - s->halo, x1 + s->halo, y + s->arrow_h - 1 + s->halo,
                          0);
    for (int32_t i = 0; i < s->arrow_h; i++) {
        int32_t half = s->arrow_h / 2, d = i < half ? half - i : i - half;
        if (left)
            dk_range_markers_fill(c, edge + d, y + i, x1, y + i, 1);
        else
            dk_range_markers_fill(c, x0, y + i, edge - d, y + i, 1);
    }
}

/**
 * Draws the markers over the canvas box `c`.
 * @param c the box; NULL or a canvas without `fill_rect` draws nothing
 * @param view the window and the two frames; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_range_markers_draw(const dk_canvas *c, const dk_range_markers_view *view,
                                         const dk_range_markers_style *style)
{
    dk_range_markers_style stock;
    int32_t h, ax, bx, ytop, ybot;
    int a_in, b_in, a_active;
    if (!c || !view || !c->fill_rect)
        return;
    if (!style) {
        stock = dk_range_markers_style_stock();
        style = &stock;
    }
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
        dk_range_markers_fill(c, x - style->halo, ytop, x + style->halo, ybot, 0);
        if (active) {
            dk_range_markers_fill(c, x, ytop, x, ybot, 1);
        } else {
            for (int32_t y = ytop; y <= ybot; y += style->dot_pitch)
                dk_range_markers_fill(c, x, y, x, y, 1);
        }
    }
    if (view->end_frame >= view->start_frame)
        dk_range_markers_fill(c, ax, ybot, bx, ybot, 1); /* the rail: the selection */
    if (a_in) {
        int hang_left = ax - style->flag_w + 1 >= 0;
        dk_range_markers_flag(c, style, ax, ytop, hang_left, 1);
    } else {
        dk_range_markers_arrow(c, style, view->start_frame < view->window.first, ytop);
    }
    if (b_in) {
        int hang_right = bx + style->flag_w - 1 <= (int32_t)view->window.columns - 1;
        dk_range_markers_flag(c, style, bx, ybot - style->flag_h + 1, !hang_right, 0);
    } else {
        dk_range_markers_arrow(c, style, view->end_frame < view->window.first,
                               ybot - style->arrow_h + 1);
    }
}
#endif
