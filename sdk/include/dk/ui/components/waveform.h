/* <dk/ui/components/waveform.h>: the waveform of a sample with its START and END markers, drawn over the canvas box it is given (the whole box is the plot). It only draws: the caller owns every
   array and number in `dk_waveform_view`; there is no service call, no allocation, no state of its own and no knowledge of a device. The stock source is the Digitakt II slice editor (finding 207
   section 6 [V]); the Digitone II and the Syntakt have no stock waveform view and use this look (<dk/ui/metrics/waveform.h> lists what is stock and what is ours).
   Marks, all clear-haloed so they read over a loud waveform: a marker is a line over the full height, solid when it is the active one and dotted (the stock slice line) when not, with a flag
   (START's at the top, hanging left of its line; END's at the bottom, hanging right; each flips at the box edge). A marker outside the view is an arrow at that side, pointing outwards, at its flag row.
   A rail along the bottom joins the markers when END is not before START. The playhead, when the caller gives a frame inside the view, is a line 2 pixels wide over the full height, with no flag.
   Status: EMPTY and LOADING draw the zero line and the markers and no waveform; READY draws the peaks; NO_DETAIL draws the peaks as given (the overview) and the text NO DETAIL in the middle of the plot, on a clear
   box, so that it cannot meet a label outside the box. A transient answer of a fetch is never data: the caller passes a window only when it holds one, and `held` is a window it kept from before.
   Labels, values and the zoom readout are the page's business. */
#ifndef DK_UI_COMPONENTS_WAVEFORM_H
#define DK_UI_COMPONENTS_WAVEFORM_H
#include <dk/platform/canvas.h>
#include <dk/sample/pool.h>
#include <dk/ui/metrics/waveform.h>

/** What the box shows. */
typedef enum dk_waveform_status {
    DK_WAVEFORM_EMPTY = 0,   /**< no sample: the zero line and the markers */
    DK_WAVEFORM_LOADING = 1, /**< the sample is not ready: the zero line and the markers */
    DK_WAVEFORM_READY = 2,   /**< the peaks */
    DK_WAVEFORM_NO_DETAIL =
        3 /**< the peaks as given and the text NO DETAIL: the backing has no detail window */
} dk_waveform_status;

/** The two markers. */
typedef enum dk_waveform_mark { DK_WAVEFORM_START = 0, DK_WAVEFORM_END = 1 } dk_waveform_mark;

/** What the waveform shows; the caller owns every pointer for the call. */
typedef struct dk_waveform_view {
    int32_t status;       /**< a `dk_waveform_status` */
    uint32_t frames;      /**< frames of the sample; 0 draws as 127 (a normalised region) */
    uint32_t first;       /**< the first frame of the view */
    uint32_t span;        /**< frames in the view; 0 is 1 */
    uint32_t start_frame; /**< the START marker */
    uint32_t end_frame;   /**< the END marker */
    int32_t active;       /**< the marker the knob turns, a `dk_waveform_mark` */
    const dk_sample_peak *overview; /**< the overview peaks, `bins` of them, or NULL */
    uint32_t bins;
    const dk_sample_peak *
        window; /**< exact columns of the view, one for each box column, or NULL (used when `window_cols` is the box width) */
    uint32_t window_cols;
    const dk_sample_peak *
        held; /**< an older window kept while the new one is pending, over frames [held_first, held_first + held_span), or NULL */
    uint32_t held_first, held_span, held_cols;
    const uint32_t
        *playhead; /**< NULL: no playhead; else the frame, drawn only when it is inside the view */
} dk_waveform_view;

/** The measurements. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_waveform_style {
    int32_t flag_w, flag_h, window_w, window_h; /**< the flag and its clear window */
    int32_t dot_pitch;                          /**< the inactive marker's dotted line */
    int32_t halo;                               /**< clear pixels round a mark */
    int32_t arrow_w, arrow_h;                   /**< the arrow of an off-screen marker */
    int32_t margin;       /**< rows kept clear above and below the loudest peak */
    uint32_t gain_max_q8; /**< the display gain limit, Q8 (256 is off) */
    int32_t playhead_w;   /**< the playhead's width */
    int32_t status_pad;   /**< clear pixels round the status text */
} dk_waveform_style;

/**
 * The stock style (<dk/ui/metrics/waveform.h>).
 * @return the measurements
 */
static inline dk_waveform_style dk_waveform_style_stock(void)
{
    dk_waveform_style s = {DK_WAVEFORM_FLAG_W,      DK_WAVEFORM_FLAG_H,     DK_WAVEFORM_WINDOW_W,
                           DK_WAVEFORM_WINDOW_H,    DK_WAVEFORM_DOT_PITCH,  DK_WAVEFORM_HALO,
                           DK_WAVEFORM_ARROW_W,     DK_WAVEFORM_ARROW_H,    DK_WAVEFORM_MARGIN,
                           DK_WAVEFORM_GAIN_MAX_Q8, DK_WAVEFORM_PLAYHEAD_W, DK_WAVEFORM_STATUS_PAD};
    return s;
}

/* Internal to dk_waveform_draw, not API. value * n / d without overflow. */
static inline uint32_t dk_waveform_fraction(uint32_t value, uint32_t n, uint32_t d)
{
    while (n && (value % d) > UINT32_MAX / n && d > 1) {
        value >>= 1;
        d >>= 1;
    }
    return (value / d) * n + (value % d) * n / d;
}

/* Internal: a fill clipped to the box [0, w) x [0, h). */
static inline void dk_waveform_fill(const dk_canvas *c, int32_t x0, int32_t y0, int32_t x1,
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

/* Internal: min and max of column x from the exact columns, the held window or the overview; 0 when no source covers it. */
static inline int dk_waveform_column(const dk_waveform_view *v, int use_columns, uint32_t bin_width,
                                     uint32_t width, uint32_t x, int32_t *omin, int32_t *omax)
{
    int32_t min = 0, max = 0;
    if (use_columns) {
        min = v->window[x].min;
        max = v->window[x].max;
    } else {
        uint32_t span = v->span ? v->span : 1;
        uint32_t f0 = v->first + dk_waveform_fraction(span, x, width);
        uint32_t f1 = v->first + dk_waveform_fraction(span, x + 1, width);
        if (f1 <= f0) /* a short sample repeats a source bin across pixels, with no holes */
            f1 = f0 + 1;
        if (v->held && v->held_cols && v->held_span && f0 >= v->held_first &&
            f1 - v->held_first <= v->held_span) {
            uint32_t c0 = dk_waveform_fraction(f0 - v->held_first, v->held_cols, v->held_span);
            uint32_t c1 = dk_waveform_fraction(f1 - 1 - v->held_first, v->held_cols, v->held_span);
            if (c1 >= v->held_cols)
                c1 = v->held_cols - 1;
            if (c0 > c1)
                c0 = c1;
            for (uint32_t i = c0; i <= c1; i++) {
                if (v->held[i].min < min)
                    min = v->held[i].min;
                if (v->held[i].max > max)
                    max = v->held[i].max;
            }
        } else {
            uint32_t lo = f0 / bin_width, hi = (f1 - 1) / bin_width;
            if (!(v->overview && v->bins))
                return 0;
            if (hi >= v->bins)
                hi = v->bins - 1;
            if (lo >= v->bins)
                lo = v->bins - 1;
            for (uint32_t i = lo; i <= hi; i++) {
                if (v->overview[i].min < min)
                    min = v->overview[i].min;
                if (v->overview[i].max > max)
                    max = v->overview[i].max;
            }
        }
    }
    *omin = min;
    *omax = max;
    return 1;
}

/* Internal: the column of a frame in the box: before the view is column 0, after it the last. */
static inline int32_t dk_waveform_x_of(const dk_waveform_view *v, uint32_t frame, uint32_t width)
{
    uint32_t span = v->span ? v->span : 1;
    if (frame < v->first)
        return 0;
    if (frame - v->first > span)
        return (int32_t)width - 1;
    return (int32_t)dk_waveform_fraction(frame - v->first, width - 1, span);
}

/* Internal: a flag with its halo. The box is `flag_w` wide with the line's column at its `line` end; the window holds an arrow pointing right (`right`) or left. */
static inline void dk_waveform_flag(const dk_canvas *c, const dk_waveform_style *s, int32_t x,
                                    int32_t y, int hang_left, int right)
{
    int32_t x0 = hang_left ? x - s->flag_w + 1 : x, x1 = x0 + s->flag_w - 1;
    int32_t wx = hang_left ? x0 + 1 : x0 + s->flag_w - s->window_w - 1;
    int32_t wy = y + (s->flag_h - s->window_h) / 2, mid = wy + s->window_h / 2;
    int32_t back = wx + (right ? 1 : 2);
    dk_waveform_fill(c, x0 - s->halo, y - s->halo, x1 + s->halo, y + s->flag_h - 1 + s->halo, 0);
    dk_waveform_fill(c, x0, y, x1, y + s->flag_h - 1, 1);
    dk_waveform_fill(c, wx, wy, wx + s->window_w - 1, wy + s->window_h - 1, 0);
    dk_waveform_fill(c, back, mid - 1, back, mid + 1, 1);
    dk_waveform_fill(c, back + (right ? 1 : -1), mid, back + (right ? 1 : -1), mid, 1);
}

/* Internal: the arrow of a marker outside the view at the plot edge `left` or right, its first row `y`, pointing outwards, with its halo. */
static inline void dk_waveform_arrow(const dk_canvas *c, const dk_waveform_style *s, int left,
                                     int32_t y)
{
    int32_t w = (int32_t)c->width, edge = left ? 0 : w - 1;
    int32_t x0 = left ? 0 : w - s->arrow_w, x1 = x0 + s->arrow_w - 1;
    dk_waveform_fill(c, x0 - s->halo, y - s->halo, x1 + s->halo, y + s->arrow_h - 1 + s->halo, 0);
    for (int32_t i = 0; i < s->arrow_h; i++) {
        int32_t half = s->arrow_h / 2, d = i < half ? half - i : i - half;
        if (left)
            dk_waveform_fill(c, edge + d, y + i, x1, y + i, 1);
        else
            dk_waveform_fill(c, x0, y + i, edge - d, y + i, 1);
    }
}

/**
 * Draws the waveform over the whole canvas box `c`.
 * @param c the plot box; NULL or a canvas without `fill_rect` draws nothing
 * @param view what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_waveform_draw(const dk_canvas *c, const dk_waveform_view *view,
                                    const dk_waveform_style *style)
{
    dk_waveform_style stock;
    uint32_t width, frames, bin_width, gain = 256;
    int32_t h, mid, radius, ax, bx, ytop, ybot;
    int draws, use_columns, a_in, b_in, a_active;
    if (!c || !view || !c->fill_rect)
        return;
    if (!style) {
        stock = dk_waveform_style_stock();
        style = &stock;
    }
    width = c->width;
    h = (int32_t)c->height;
    if (width < 2 || h < 8)
        return;
    frames = view->frames ? view->frames : 127;
    bin_width = (frames + DK_SAMPLE_PEAK_BINS - 1) / DK_SAMPLE_PEAK_BINS;
    mid = (h - 1) / 2;
    radius = (h - 1) / 2 - style->margin;
    use_columns = view->window && view->window_cols == width;
    draws = (view->status == DK_WAVEFORM_READY || view->status == DK_WAVEFORM_NO_DETAIL) &&
            (use_columns || (view->held && view->held_cols && view->held_span) ||
             (view->overview && view->bins));
    c->fill_rect(c, 0, 0, (int32_t)width - 1, h - 1, 0);
    if (draws) {
        if (style->gain_max_q8 > 256) {
            uint32_t amp = 0;
            for (uint32_t x = 0; x < width; x++) {
                int32_t min, max;
                if (!dk_waveform_column(view, use_columns, bin_width, width, x, &min, &max))
                    continue;
                if ((uint32_t)-min > amp)
                    amp = (uint32_t)-min;
                if ((uint32_t)max > amp)
                    amp = (uint32_t)max;
            }
            if (amp) {
                gain = 32767u * 256u / amp;
                if (gain < 256)
                    gain = 256;
                if (gain > style->gain_max_q8)
                    gain = style->gain_max_q8;
            }
        }
        for (uint32_t x = 0; x < width; x++) {
            int32_t min, max;
            if (!dk_waveform_column(view, use_columns, bin_width, width, x, &min, &max))
                continue;
            min = (int32_t)(((int64_t)min * (int32_t)gain) >> 8);
            max = (int32_t)(((int64_t)max * (int32_t)gain) >> 8);
            min = min < -32768 ? -32768 : min;
            max = max > 32767 ? 32767 : max;
            dk_waveform_fill(c, (int32_t)x, mid - max * radius / 32768, (int32_t)x,
                             mid - min * radius / 32768, 1);
        }
    } else {
        dk_waveform_fill(c, 0, mid, (int32_t)width - 1, mid,
                         1); /* the zero line: the region is there */
    }
    ytop = 0;
    ybot = h - 1;
    ax = dk_waveform_x_of(view, view->start_frame, width);
    bx = dk_waveform_x_of(view, view->end_frame, width);
    a_in = view->start_frame >= view->first &&
           view->start_frame - view->first <= (view->span ? view->span : 1);
    b_in = view->end_frame >= view->first &&
           view->end_frame - view->first <= (view->span ? view->span : 1);
    a_active = view->active != DK_WAVEFORM_END;
    for (
        int pass = 0; pass < 2;
        pass++) { /* lines: the markers in view, the active one drawn last, solid; the other dotted */
        int is_a = pass == 0 ? !a_active : a_active;
        int in = is_a ? a_in : b_in, active = is_a == a_active;
        int32_t x = is_a ? ax : bx;
        if (!in)
            continue;
        dk_waveform_fill(c, x - style->halo, ytop, x + style->halo, ybot, 0);
        if (active) {
            dk_waveform_fill(c, x, ytop, x, ybot, 1);
        } else {
            for (int32_t y = ytop; y <= ybot; y += style->dot_pitch)
                dk_waveform_fill(c, x, y, x, y, 1);
        }
    }
    if (view->end_frame >= view->start_frame)
        dk_waveform_fill(c, ax, ybot, bx, ybot, 1); /* the rail: the selection */
    if (a_in) {
        int hang_left = ax - style->flag_w + 1 >= 0;
        dk_waveform_flag(c, style, ax, ytop, hang_left, 1);
    } else {
        dk_waveform_arrow(c, style, view->start_frame < view->first, ytop);
    }
    if (b_in) {
        int hang_right = bx + style->flag_w - 1 <= (int32_t)width - 1;
        dk_waveform_flag(c, style, bx, ybot - style->flag_h + 1, !hang_right, 0);
    } else {
        dk_waveform_arrow(c, style, view->end_frame < view->first, ybot - style->arrow_h + 1);
    }
    if (view->playhead && *view->playhead >= view->first &&
        *view->playhead - view->first <= (view->span ? view->span : 1)) {
        int32_t px = dk_waveform_x_of(view, *view->playhead, width);
        dk_waveform_fill(c, px - style->halo, 0, px + style->playhead_w - 1 + style->halo, h - 1,
                         0);
        dk_waveform_fill(c, px, 0, px + style->playhead_w - 1, h - 1, 1);
    }
    if (view->status == DK_WAVEFORM_NO_DETAIL && c->text && c->text_width) {
        static const char word[] = "NO DETAIL";
        int32_t tw = c->text_width(c, word), th = 6, pad = style->status_pad;
        int32_t x0 = ((int32_t)width - tw) / 2, y0 = (h - th) / 2;
        dk_waveform_fill(c, x0 - pad, y0 - pad, x0 + tw - 1 + pad, y0 + th - 1 + pad, 0);
        c->text(c, x0, y0, word);
    }
}
#endif
