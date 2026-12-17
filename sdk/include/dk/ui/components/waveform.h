/* <dk/ui/components/waveform.h>: the waveform of a sample with its START and END markers, drawn over the canvas box it is given (the whole box is the plot). It is the composition of three widgets
   and the status text: <dk/ui/widgets/peaks.h> (the min and max columns, or the zero line), <dk/ui/widgets/range_markers.h> (the markers) and <dk/ui/widgets/playhead.h> (a line at a frame). It
   only draws: the caller owns every array and number in `dk_waveform_view`; there is no service call, no allocation, no state of its own and no knowledge of a device. Which frames are visible is
   `dk_frame_window` (<dk/sample/frame_window.h>), which the sample viewport gives. The stock source is the Digitakt II slice editor (finding 207 section 6 [V]); the Digitone II and the Syntakt have no
   stock waveform view and use this look (the metrics of the three widgets list what is stock and what is ours).
   Status: EMPTY and LOADING draw the zero line and the markers and no waveform; READY draws the peaks; NO_DETAIL draws the peaks as given (the overview) and the text NO DETAIL in the middle of the plot,
   on a band of its own cleared whole over the full height (the text's columns and a pad each side, so no sliver of a peak stays round the text), so that it cannot meet a label outside the box. A transient answer of a fetch is never data: the caller passes
   exact columns only when it holds them, and `held` is a window it kept from before. The playhead, when the caller gives a frame inside the view, is drawn last, inverting its column.
   Labels, values and the zoom readout are the page's business. */
#ifndef DK_UI_COMPONENTS_WAVEFORM_H
#define DK_UI_COMPONENTS_WAVEFORM_H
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
    int32_t status;  /**< a `dk_waveform_status` */
    uint32_t frames; /**< frames of the sample; 0 draws as 127 (a normalised region) */
    dk_frame_window
        window; /**< the visible frames and the plot's columns (the viewport's `window`) */
    uint32_t start_frame;           /**< the START marker */
    uint32_t end_frame;             /**< the END marker */
    int32_t active;                 /**< the marker the knob turns, a `dk_range_mark` */
    const dk_sample_peak *overview; /**< the overview peaks, `bins` of them, or NULL */
    uint32_t bins;
    const dk_sample_peak *
        exact; /**< one peak for each column of the window, or NULL (used when `exact_cols` is the window's columns) */
    uint32_t exact_cols;
    const dk_sample_peak *
        held; /**< an older window kept while the new one is pending, over frames [held_first, held_first + held_span), or NULL */
    uint32_t held_first, held_span, held_cols;
    const uint32_t *
        playhead; /**< NULL: no playhead; else the frame, drawn only when it is inside the window */
} dk_waveform_view;

/** The measurements: those of the parts, and the pad of the status box. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_waveform_style {
    dk_peaks_style peaks;
    dk_range_markers_style markers;
    dk_playhead_style playhead;
    int32_t status_pad; /**< clear pixels round the status text */
} dk_waveform_style;

/**
 * The stock style (<dk/ui/metrics/waveform.h> and the metrics of the parts).
 * @return the measurements
 */
static inline dk_waveform_style dk_waveform_style_stock(void)
{
    dk_waveform_style s;
    s.peaks = dk_peaks_style_stock();
    s.markers = dk_range_markers_style_stock();
    s.playhead = dk_playhead_style_stock();
    s.status_pad = DK_WAVEFORM_STATUS_PAD;
    return s;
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
    dk_peaks_view peaks = {0};
    dk_range_markers_view markers;
    if (!c || !view || !c->fill_rect)
        return;
    if (!style) {
        stock = dk_waveform_style_stock();
        style = &stock;
    }
    if (c->width < 2 || c->height < 8)
        return;
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    peaks.frames = view->frames;
    peaks.window = view->window;
    if (view->status == DK_WAVEFORM_READY || view->status == DK_WAVEFORM_NO_DETAIL) {
        peaks.overview = view->overview;
        peaks.bins = view->bins;
        peaks.exact = view->exact;
        peaks.exact_cols = view->exact_cols;
        peaks.held = view->held;
        peaks.held_first = view->held_first;
        peaks.held_span = view->held_span;
        peaks.held_cols = view->held_cols;
    }
    dk_peaks_draw(c, &peaks, &style->peaks);
    if (view->status == DK_WAVEFORM_NO_DETAIL && c->text && c->text_width) {
        /* the status band: the columns of the text and its pad, cleared over the full height, so no sliver of a peak is left above, below or beside the text */
        int32_t pad = style->status_pad, tw = c->text_width(c, "NO DETAIL");
        int32_t x0 = ((int32_t)c->width - tw) / 2 - pad;
        c->fill_rect(c, x0, 0, x0 + tw + 2 * pad - 1, (int32_t)c->height - 1, 0);
    }
    markers.window = view->window;
    markers.start_frame = view->start_frame;
    markers.end_frame = view->end_frame;
    markers.active = view->active;
    dk_range_markers_draw(c, &markers, &style->markers);
    if (view->playhead)
        dk_playhead_draw(c, &view->window, *view->playhead, &style->playhead);
    if (view->status == DK_WAVEFORM_NO_DETAIL && c->text && c->text_width) {
        static const char word[] = "NO DETAIL";
        int32_t tw = c->text_width(c, word), pad = style->status_pad;
        int32_t th = c->text_height_in ? c->text_height_in(c, DK_FONT_SMALL) : DK_FONT_SMALL_HEIGHT;
        int32_t x0 = ((int32_t)c->width - tw) / 2, y0 = ((int32_t)c->height - th) / 2;
        c->fill_rect(c, x0 - pad, y0 - pad, x0 + tw - 1 + pad, y0 + th - 1 + pad, 0);
        c->text(c, x0, y0, word);
    }
}
#endif
