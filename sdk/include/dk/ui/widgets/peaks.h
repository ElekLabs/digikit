/* <dk/ui/widgets/peaks.h>: the min and max of a sample, one vertical line for each column of the box it is given, or the zero line when no source is given. It only draws over what is there (the caller
   clears the box first): the caller owns every array and number in `dk_peaks_view`; there is no service call, no state and no knowledge of a device or of what the peaks mean. Where the frames
   are is `dk_frame_window` (<dk/sample/frame_window.h>); the stock look is the Digitakt II slice editor's (<dk/ui/metrics/peaks.h>).
   Sources, in order: the exact columns of the window when `exact_cols` is the window's column count; else for each column the held window where it covers the column's frames; else the
   overview (the sample cut in `DK_SAMPLE_PEAK_BINS` bins). No source at all draws the zero line. A column of a short sample repeats a bin, with no holes. */
#ifndef DK_UI_WIDGETS_PEAKS_H
#define DK_UI_WIDGETS_PEAKS_H
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/sample/pool.h>
#include <dk/ui/metrics/peaks.h>

/** What the peaks show; the caller owns every pointer for the call. */
typedef struct dk_peaks_view {
    uint32_t
        frames; /**< frames of the sample, which sets the width of an overview bin; 0 draws as 127 */
    dk_frame_window window;         /**< the visible frames and the columns */
    const dk_sample_peak *overview; /**< the overview peaks, `bins` of them, or NULL */
    uint32_t bins;
    const dk_sample_peak *
        exact; /**< one peak for each column of the window, or NULL; used when `exact_cols` equals `window.columns` */
    uint32_t exact_cols;
    const dk_sample_peak *
        held; /**< an older window kept while the new one is pending, over frames [held_first, held_first + held_span), or NULL */
    uint32_t held_first, held_span, held_cols;
} dk_peaks_view;

/** The measurements. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_peaks_style {
    int32_t margin;       /**< rows kept clear above and below the loudest peak */
    uint32_t gain_max_q8; /**< the display gain limit, Q8 (256 is off) */
} dk_peaks_style;

/**
 * The stock style (<dk/ui/metrics/peaks.h>).
 * @return the measurements
 */
static inline dk_peaks_style dk_peaks_style_stock(void)
{
    dk_peaks_style s = {DK_PEAKS_MARGIN, DK_PEAKS_GAIN_MAX_Q8};
    return s;
}

/* Internal: the peak of column x from the exact columns, the held window or the overview; 0 when no source covers it. */
static inline int dk_peaks_column(const dk_peaks_view *v, int use_exact, uint32_t bin_width,
                                  uint32_t x, int32_t *omin, int32_t *omax)
{
    int32_t min = 0, max = 0;
    if (use_exact) {
        min = v->exact[x].min;
        max = v->exact[x].max;
    } else {
        uint32_t f0 = dk_frame_window_frame(&v->window, x);
        uint32_t f1 = dk_frame_window_frame(&v->window, x + 1);
        if (f1 <= f0) /* a short sample repeats a source bin across columns, with no holes */
            f1 = f0 + 1;
        if (v->held && v->held_cols && v->held_span && f0 >= v->held_first &&
            f1 - v->held_first <= v->held_span) {
            uint32_t c0 = dk_frame_window_scale(f0 - v->held_first, v->held_cols, v->held_span);
            uint32_t c1 = dk_frame_window_scale(f1 - 1 - v->held_first, v->held_cols, v->held_span);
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

/**
 * Draws the peaks over the canvas box `c`, one line for each column of the window, or the zero line when no source is given.
 * @param c the box; NULL or a canvas without `fill_rect` draws nothing
 * @param view what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_peaks_draw(const dk_canvas *c, const dk_peaks_view *view,
                                 const dk_peaks_style *style)
{
    dk_peaks_style stock;
    uint32_t width, bin_width, gain = 256;
    int32_t h, mid, radius;
    int use_exact, draws;
    if (!c || !view || !c->fill_rect)
        return;
    if (!style) {
        stock = dk_peaks_style_stock();
        style = &stock;
    }
    width = view->window.columns;
    h = (int32_t)c->height;
    if (width < 2 || h < 8)
        return;
    bin_width =
        ((view->frames ? view->frames : 127) + DK_SAMPLE_PEAK_BINS - 1) / DK_SAMPLE_PEAK_BINS;
    mid = (h - 1) / 2;
    radius = (h - 1) / 2 - style->margin;
    use_exact = view->exact && view->exact_cols == width;
    draws = use_exact || (view->held && view->held_cols && view->held_span) ||
            (view->overview && view->bins);
    if (!draws) {
        c->fill_rect(c, 0, mid, (int32_t)width - 1, mid,
                     1); /* the zero line: the region is there */
        return;
    }
    if (style->gain_max_q8 > 256) {
        uint32_t amp = 0;
        for (uint32_t x = 0; x < width; x++) {
            int32_t min, max;
            if (!dk_peaks_column(view, use_exact, bin_width, x, &min, &max))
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
        if (!dk_peaks_column(view, use_exact, bin_width, x, &min, &max))
            continue;
        min = (int32_t)(((int64_t)min * (int32_t)gain) >> 8);
        max = (int32_t)(((int64_t)max * (int32_t)gain) >> 8);
        min = min < -32768 ? -32768 : min;
        max = max > 32767 ? 32767 : max;
        c->fill_rect(c, (int32_t)x, mid - max * radius / 32768, (int32_t)x,
                     mid - min * radius / 32768, 1);
    }
}
#endif
