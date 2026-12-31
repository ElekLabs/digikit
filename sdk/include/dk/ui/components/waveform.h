/**
 * @file dk/ui/components/waveform.h
 * The waveform view draws a sample with its START and END markers, a loop start marker, hatched parts and a playhead.
 *
 * Use it on a screen that edits a part of a sample. Give `dk_waveform_draw` the box of the plot and a view: the peaks of the sample, the visible frames and the markers. It only draws. You own all arrays, and they must stay valid during the call.
 *
 * Set the columns of `view.window` to the width of the box. Limits: the box must be at least 2 columns wide and 8 rows high.
 */
#ifndef DK_UI_COMPONENTS_WAVEFORM_H
#define DK_UI_COMPONENTS_WAVEFORM_H
/* For maintainers: it is made of <dk/ui/widgets/peaks.h>, range_markers.h and playhead.h. The stock source is the Digitakt II slice editor (finding 207 section 6); the Digitone II
   and the Syntakt have no stock waveform view. `dk_frame_window` is what the sample viewport gives. The drawing is in runtime/apps/ui-components/src/waveform.c. */
#include <stddef.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>
#include <dk/ui/metrics/waveform.h>
#include <dk/ui/widgets/peaks.h>
#include <dk/ui/widgets/playhead.h>
#include <dk/ui/widgets/range_markers.h>

/** The state of the sample, which sets what the view draws. */
typedef enum dk_waveform_status {
    DK_WAVEFORM_EMPTY = 0,   /**< no sample: the zero line and the markers */
    DK_WAVEFORM_LOADING = 1, /**< the sample is not ready: the zero line and the markers */
    DK_WAVEFORM_READY = 2,   /**< the peaks and the markers */
    DK_WAVEFORM_NO_DETAIL =
        3 /**< the peaks that you give and the text NO DETAIL, when there are no detailed peaks */
} dk_waveform_status;

/** What the waveform shows. Make it with `dk_waveform_view_make`. */
typedef struct dk_waveform_view {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_waveform_view_make` sets it; do not change it */
    int32_t status;         /**< a `dk_waveform_status` */
    uint32_t frames;        /**< the number of frames of the sample; 0 counts as 127 */
    dk_frame_window window; /**< the visible frames and the number of columns of the plot */
    uint32_t start_frame;   /**< the frame of the START marker */
    uint32_t end_frame;     /**< the frame of the END marker */
    int32_t active;         /**< the marker that the knob moves, a `dk_range_mark` */
    const dk_sample_peak
        *overview; /**< the overview peaks of the whole sample, `bins` of them; NULL for none */
    uint32_t bins; /**< the number of peaks in `overview` */
    const dk_sample_peak *
        exact; /**< one peak for each visible column, or NULL; used only when `exact_cols` is the number of columns */
    uint32_t exact_cols; /**< the number of peaks in `exact` */
    const dk_sample_peak *
        held; /**< peaks of an older window, shown while the new ones are not ready; NULL for none */
    uint32_t held_first; /**< the first frame of the `held` peaks */
    uint32_t held_span;  /**< the number of frames of the `held` peaks */
    uint32_t held_cols;  /**< the number of `held` peaks */
    const uint32_t *
        playhead; /**< the frame of the playhead; NULL for no playhead. It is drawn only inside the window */
    const uint32_t *
        loop_frame; /**< the frame of the loop start marker; NULL for none. @since runtime 0.21.8 */
    const dk_peaks_hatch *
        hatches; /**< the parts of the wave to hatch, `hatch_count` of them; NULL for none. @since runtime 0.21.8 */
    uint32_t hatch_count; /**< the number of `hatches`. @since runtime 0.21.8 */
} dk_waveform_view;

/** The smallest `size` that a `dk_waveform_view` can have. It never changes. */
enum { DK_WAVEFORM_VIEW_SIZE_V1 = offsetof(dk_waveform_view, playhead) + sizeof(const uint32_t *) };

/**
 * Returns an empty view: status `DK_WAVEFORM_EMPTY` and no playhead. Set the other members after it.
 * @return the view
 */
static inline dk_waveform_view dk_waveform_view_make(void)
{
    return (dk_waveform_view){.size = (uint32_t)sizeof(dk_waveform_view)};
}

/** The measurements of a waveform view. Get them with `dk_waveform_style_stock`. The pointers to the styles of the parts must stay valid during the draw call. */
typedef struct dk_waveform_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_waveform_style_stock` sets it; do not change it */
    const dk_peaks_style *peaks; /**< the style of the peaks, or NULL for the stock style */
    const dk_range_markers_style
        *markers; /**< the style of the markers, or NULL for the stock style */
    const dk_playhead_style
        *playhead;      /**< the style of the playhead, or NULL for the stock style */
    int32_t status_pad; /**< the clear pixels around the status text */
} dk_waveform_style;

/** The smallest `size` that a `dk_waveform_style` can have. It never changes. */
enum { DK_WAVEFORM_STYLE_SIZE_V1 = offsetof(dk_waveform_style, status_pad) + sizeof(int32_t) };

/**
 * Returns the stock style, with the stock style for each part.
 * @return the style
 */
static inline dk_waveform_style dk_waveform_style_stock(void)
{
    return (dk_waveform_style){(uint32_t)sizeof(dk_waveform_style), NULL, NULL, NULL,
                               DK_WAVEFORM_STATUS_PAD};
}

/**
 * Draws the waveform over the whole box `c`.
 * @param c the plot box; NULL, or a canvas without a `fill_rect` call, draws nothing
 * @param view what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style. When the `size` of the view or of `style` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.6
 */
void dk_waveform_draw(const dk_canvas *c, const dk_waveform_view *view,
                      const dk_waveform_style *style);
#endif
