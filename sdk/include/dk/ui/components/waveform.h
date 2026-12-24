/* <dk/ui/components/waveform.h>: the waveform of a sample with its START and END markers, drawn over the canvas box it is given (the whole box is the plot). It is the composition of three widgets
   and the status text: <dk/ui/widgets/peaks.h> (the min and max columns, or the zero line), <dk/ui/widgets/range_markers.h> (the markers) and <dk/ui/widgets/playhead.h> (a line at a frame). It
   only draws: the caller owns every array and number in `dk_waveform_view`; there is no service call, no allocation, no state of its own and no knowledge of a device. Which frames are visible is
   `dk_frame_window` (<dk/sample/frame_window.h>), which the sample viewport gives. The stock source is the Digitakt II slice editor (finding 207 section 6 [V]); the Digitone II and the Syntakt have no
   stock waveform view and use this look (the metrics of the three widgets list what is stock and what is ours).
   Status: EMPTY and LOADING draw the zero line and the markers and no waveform; READY draws the peaks; NO_DETAIL draws the peaks as given (the overview) and the text NO DETAIL in the middle of the plot,
   on a band of its own cleared whole over the full height (the text's columns and a pad each side, so no sliver of a peak stays round the text), so that it cannot meet a label outside the box. A transient answer of a fetch is never data: the caller passes
   exact columns only when it holds them, and `held` is a window it kept from before. The playhead, when the caller gives a frame inside the view, is drawn last, inverting its column.
   Labels, values and the zoom readout are the page's business.
   The drawing is the system package's (runtime/apps/ui-components/src/waveform.c): `dk_waveform_draw` is an import. */
#ifndef DK_UI_COMPONENTS_WAVEFORM_H
#define DK_UI_COMPONENTS_WAVEFORM_H
#include <stddef.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/font_metrics.h>
#include <dk/ui/metrics/waveform.h>
#include <dk/ui/widgets/peaks.h>
#include <dk/ui/widgets/playhead.h>
#include <dk/ui/widgets/range_markers.h>

/** What the box shows. */
typedef enum dk_waveform_status {
    DK_WAVEFORM_EMPTY = 0,   /**< no sample: the zero line and the markers */
    DK_WAVEFORM_LOADING = 1, /**< the sample is not ready: the zero line and the markers */
    DK_WAVEFORM_READY = 2,   /**< the peaks */
    DK_WAVEFORM_NO_DETAIL =
        3 /**< the peaks as given and the text NO DETAIL: the backing has no detail window */
} dk_waveform_status;

/** What the waveform shows; the caller owns every pointer for the call. */
typedef struct dk_waveform_view {
    uint32_t size;   /**< bytes of this struct, written by `dk_waveform_view_make` */
    int32_t status;  /**< a `dk_waveform_status` */
    uint32_t frames; /**< frames of the sample; 0 draws as 127 (a normalised region) */
    dk_frame_window
        window; /**< the visible frames and the plot's columns (the viewport's `window`) */
    uint32_t start_frame;           /**< the START marker */
    uint32_t end_frame;             /**< the END marker */
    int32_t active;                 /**< the marker the knob turns, a `dk_range_mark` */
    const dk_sample_peak *overview; /**< the overview peaks, `bins` of them, or NULL */
    uint32_t bins;                  /**< the peaks in `overview` */
    const dk_sample_peak *
        exact; /**< one peak for each column of the window, or NULL (used when `exact_cols` is the window's columns) */
    uint32_t exact_cols; /**< the columns `exact` holds */
    const dk_sample_peak *
        held; /**< an older window kept while the new one is pending, over frames [held_first, held_first + held_span), or NULL */
    uint32_t held_first; /**< the first frame the held window covers */
    uint32_t held_span;  /**< the frames the held window covers */
    uint32_t held_cols;  /**< the columns the held window had */
    const uint32_t *
        playhead; /**< NULL: no playhead; else the frame, drawn only when it is inside the window */
} dk_waveform_view;

/** The size of the first version of `dk_waveform_view`: the least `size` it may have. Never changes. */
enum { DK_WAVEFORM_VIEW_SIZE_V1 = offsetof(dk_waveform_view, playhead) + sizeof(const uint32_t *) };

/**
 * The one constructor of a waveform view: its `size`, the status EMPTY and every other field zero (no sample, no playhead). Set the fields after it.
 * @return the view
 */
static inline dk_waveform_view dk_waveform_view_make(void)
{
    return (dk_waveform_view){.size = (uint32_t)sizeof(dk_waveform_view)};
}

/** The measurements: the pad of the status box and the styles of the parts. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). The part styles are pointers, so that a part's struct can grow without moving a later field; the caller owns them for the call only. */
typedef struct dk_waveform_style {
    uint32_t size;               /**< bytes of this struct, written by `dk_waveform_style_stock` */
    const dk_peaks_style *peaks; /**< the peaks' style, or NULL for the stock one */
    const dk_range_markers_style *markers; /**< the markers' style, or NULL for the stock one */
    const dk_playhead_style *playhead;     /**< the playhead's style, or NULL for the stock one */
    int32_t status_pad;                    /**< clear pixels round the status text */
} dk_waveform_style;

/** The size of the first version of `dk_waveform_style`. Never changes. */
enum { DK_WAVEFORM_STYLE_SIZE_V1 = offsetof(dk_waveform_style, status_pad) + sizeof(int32_t) };

/**
 * The stock style (<dk/ui/metrics/waveform.h>), with the `size` of this module's struct and every part style NULL (stock).
 * @return the stock measurements
 */
static inline dk_waveform_style dk_waveform_style_stock(void)
{
    return (dk_waveform_style){(uint32_t)sizeof(dk_waveform_style), NULL, NULL, NULL,
                               DK_WAVEFORM_STATUS_PAD};
}

/**
 * Draws the waveform over the whole canvas box `c`. An import of the system package.
 * @param c the plot box; NULL or a canvas without `fill_rect` draws nothing
 * @param view what to show, made by `dk_waveform_view_make`; NULL draws nothing
 * @param style the measurements, made by `dk_waveform_style_stock`; NULL for the stock style
 */
void dk_waveform_draw(const dk_canvas *c, const dk_waveform_view *view,
                      const dk_waveform_style *style);
#endif
