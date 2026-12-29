/**
 * @file dk/ui/widgets/peaks.h
 * The peaks widget draws the waveform of a sample: one vertical line in each column, from the lowest to the highest value.
 *
 * Use it for a plot of your own; `dk_waveform_draw` also draws it. Give `dk_peaks_draw` the box and the peak arrays that you have. Clear the box before the call. With no peaks, it draws the zero line.
 *
 * Limits: the window must have at least 2 columns, and the box must be at least 8 rows high.
 */
#ifndef DK_UI_WIDGETS_PEAKS_H
#define DK_UI_WIDGETS_PEAKS_H
/* For maintainers: the stock look is the Digitakt II slice editor (finding 207 section 6); the numbers are in <dk/ui/metrics/peaks.h>. The drawing is in
   runtime/apps/ui-components/src/peaks.c, in the system package. */
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/sample/pool.h>
#include <dk/ui/metrics/peaks.h>
#include <stddef.h>

/* PROTOTYPE (lane/xfade-look): a loop crossfade, as two pieces in frames; each is `first` to `end` (not included) and lies
   beside a marker. The wave is hatched inside a triangle over each piece, its right angle at the marker. */
typedef struct dk_peaks_fade {
    uint32_t in_first, in_end;   /* the piece outside the loop */
    uint32_t out_first, out_end; /* the piece of the loop */
    int32_t reverse; /* 0: the markers are at the ends of the pieces; 1: at their starts */
} dk_peaks_fade;

/** What the peaks show. Make it with `dk_peaks_view_make`. You own all arrays, and they must stay valid during the draw call. For each column the call uses `exact`, else `held`, else `overview`. */
typedef struct dk_peaks_view {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_peaks_view_make` sets it; do not change it */
    uint32_t
        frames; /**< the number of frames of the sample; it sets the width of an overview peak. 0 counts as 127 */
    dk_frame_window window; /**< the visible frames and the number of columns */
    const dk_sample_peak *
        overview; /**< the peaks of the whole sample, in `DK_SAMPLE_PEAK_BINS` parts, `bins` of them; NULL for none */
    uint32_t bins; /**< the number of peaks in `overview` */
    const dk_sample_peak *
        exact; /**< one peak for each visible column, or NULL; used only when `exact_cols` is equal to `window.columns` */
    uint32_t exact_cols; /**< the number of peaks in `exact` */
    const dk_sample_peak *
        held; /**< peaks of an older window, over the frames from `held_first` to `held_first + held_span`, shown while the new ones are not ready; NULL for none */
    uint32_t held_first;       /**< the first frame of the `held` peaks */
    uint32_t held_span;        /**< the number of frames of the `held` peaks */
    uint32_t held_cols;        /**< the number of `held` peaks */
    const dk_peaks_fade *fade; /**< PROTOTYPE: NULL for none */
} dk_peaks_view;

/** The smallest `size` that a `dk_peaks_view` and a `dk_peaks_style` can have. They never change. */
enum {
    DK_PEAKS_VIEW_SIZE_V1 = offsetof(dk_peaks_view, held_cols) + sizeof(uint32_t),
    DK_PEAKS_STYLE_SIZE_V1 = 12
};

/**
 * Returns a view with no peaks and no window. Set the members after it.
 * @return the view
 */
static inline dk_peaks_view dk_peaks_view_make(void)
{
    return (dk_peaks_view){.size = (uint32_t)sizeof(dk_peaks_view)};
}

/** The measurements of the peaks. Get the stock values with `dk_peaks_style_stock`, change the fields that you need, and give the struct to `dk_peaks_draw`. */
typedef struct dk_peaks_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_peaks_style_stock` sets it; do not change it */
    int32_t margin;       /**< the clear rows above and below the highest peak */
    uint32_t gain_max_q8; /**< the most gain for a quiet sample, times 256; 256 or less: no gain */
} dk_peaks_style;

/**
 * Returns the style of the stock peaks.
 * @return the style
 */
static inline dk_peaks_style dk_peaks_style_stock(void)
{
    return (dk_peaks_style){(uint32_t)sizeof(dk_peaks_style), DK_PEAKS_MARGIN,
                            DK_PEAKS_GAIN_MAX_Q8};
}

/**
 * Draws the peaks over the box `c`, one line for each column of the window.
 * @param c the box of the plot; NULL or a canvas without a `fill_rect` call draws nothing
 * @param view what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style. When the `size` of the view or the style is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.6
 */
void dk_peaks_draw(const dk_canvas *c, const dk_peaks_view *view, const dk_peaks_style *style);
#endif
