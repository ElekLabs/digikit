/* <dk/ui/widgets/peaks.h>: the min and max of a sample, one vertical line for each column of the box it is given, or the zero line when no source is given. It only draws over what is there (the caller
   clears the box first): the caller owns every array and number in `dk_peaks_view`; there is no service call, no state and no knowledge of a device or of what the peaks mean. Where the frames
   are is `dk_frame_window` (<dk/sample/frame_window.h>); the stock look is the Digitakt II slice editor's (<dk/ui/metrics/peaks.h>).
   Sources, in order: the exact columns of the window when `exact_cols` is the window's column count; else for each column the held window where it covers the column's frames; else the
   overview (the sample cut in `DK_SAMPLE_PEAK_BINS` bins). No source at all draws the zero line. A column of a short sample repeats a bin, with no holes.
   The drawing is the system package's (runtime/apps/ui-components/src/peaks.c): `dk_peaks_draw` is an import. */
#ifndef DK_UI_WIDGETS_PEAKS_H
#define DK_UI_WIDGETS_PEAKS_H
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/sample/pool.h>
#include <dk/ui/metrics/peaks.h>
#include <stddef.h>

/** What the peaks show; the caller owns every pointer for the call. */
typedef struct dk_peaks_view {
    uint32_t size; /**< bytes of this struct, written by `dk_peaks_view_make` */
    uint32_t
        frames; /**< frames of the sample, which sets the width of an overview bin; 0 draws as 127 */
    dk_frame_window window;         /**< the visible frames and the columns */
    const dk_sample_peak *overview; /**< the overview peaks, `bins` of them, or NULL */
    uint32_t bins;                  /**< the peaks in `overview` */
    const dk_sample_peak *
        exact; /**< one peak for each column of the window, or NULL; used when `exact_cols` equals `window.columns` */
    uint32_t exact_cols; /**< the columns `exact` holds */
    const dk_sample_peak *
        held; /**< an older window kept while the new one is pending, over frames [held_first, held_first + held_span), or NULL */
    uint32_t held_first; /**< the first frame the held window covers */
    uint32_t held_span;  /**< the frames the held window covers */
    uint32_t held_cols;  /**< the columns the held window had */
} dk_peaks_view;

/** The size of the first version of `dk_peaks_view` and of `dk_peaks_style`: the least `size` each may have. Never changes. */
enum {
    DK_PEAKS_VIEW_SIZE_V1 = offsetof(dk_peaks_view, held_cols) + sizeof(uint32_t),
    DK_PEAKS_STYLE_SIZE_V1 = 12
};

/**
 * The one constructor of a peaks view: its `size`, and every other field zero (no source, no window). Set the fields after it.
 * @return the view
 */
static inline dk_peaks_view dk_peaks_view_make(void)
{
    return (dk_peaks_view){.size = (uint32_t)sizeof(dk_peaks_view)};
}

/** The measurements. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_peaks_style {
    uint32_t size;        /**< bytes of this struct, written by `dk_peaks_style_stock` */
    int32_t margin;       /**< rows kept clear above and below the loudest peak */
    uint32_t gain_max_q8; /**< the display gain limit, Q8 (256 is off) */
} dk_peaks_style;

/**
 * The stock style (<dk/ui/metrics/peaks.h>), with the `size` of this module's struct.
 * @return the stock measurements
 */
static inline dk_peaks_style dk_peaks_style_stock(void)
{
    return (dk_peaks_style){(uint32_t)sizeof(dk_peaks_style), DK_PEAKS_MARGIN,
                            DK_PEAKS_GAIN_MAX_Q8};
}

/**
 * Draws the peaks over the canvas box `c`, one line for each column of the window, or the zero line when no source is given. An import of the system package.
 * @param c the box; NULL or a canvas without `fill_rect` draws nothing
 * @param view what to show, made by `dk_peaks_view_make`; NULL draws nothing
 * @param style the measurements, made by `dk_peaks_style_stock`; NULL for the stock style
 */
void dk_peaks_draw(const dk_canvas *c, const dk_peaks_view *view, const dk_peaks_style *style);
#endif
