/**
 * @file dk/ui/widgets/range_markers.h
 * The range markers are the START and END lines of a part of a sample, over its waveform.
 *
 * Use them on a screen that edits a part of a sample; `dk_waveform_draw` also draws them. Give `dk_range_markers_draw` the box of the plot, the visible frames and the two frames. A marker outside the window shows as an arrow at that side. A line at the bottom joins the two markers when END is not before START.
 *
 * Limits: the window must have at least 2 columns, and the box must be at least 8 rows high.
 */
#ifndef DK_UI_WIDGETS_RANGE_MARKERS_H
#define DK_UI_WIDGETS_RANGE_MARKERS_H
/* For maintainers: the stock source is the Digitakt II slice editor (finding 207 section 6); the numbers are in <dk/ui/metrics/range_markers.h>. The drawing is in
   runtime/apps/ui-components/src/range_markers.c, in the system package. */
#include <stddef.h>
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/metrics/range_markers.h>

/** The two markers. */
typedef enum dk_range_mark {
    DK_RANGE_START = 0, /**< the START marker: its flag is at the top */
    DK_RANGE_END = 1,   /**< the END marker: its flag is at the bottom */
    DK_RANGE_LOOP = 2   /**< PROTOTYPE: the LOOP START marker: its flag is at the bottom */
} dk_range_mark;

/** What the markers show. Make it with `dk_range_markers_view_make`. */
typedef struct dk_range_markers_view {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_range_markers_view_make` sets it; do not change it */
    dk_frame_window window; /**< the visible frames and the number of columns of the box */
    uint32_t start_frame;   /**< the frame of the START marker */
    uint32_t end_frame;     /**< the frame of the END marker */
    int32_t
        active; /**< the marker that the knob moves, a `dk_range_mark`: its line is solid, the other is dotted */
    const uint32_t
        *loop; /**< PROTOTYPE: the frame where the loop starts, between the two; NULL for none */
} dk_range_markers_view;

/** The smallest `size` that a `dk_range_markers_view` and a `dk_range_markers_style` can have. They never change. */
enum {
    DK_RANGE_MARKERS_VIEW_SIZE_V1 = offsetof(dk_range_markers_view, active) + sizeof(int32_t),
    DK_RANGE_MARKERS_STYLE_SIZE_V1 = 36
};

/**
 * Returns a view with all other members zero. Set them after it.
 * @return the view
 */
static inline dk_range_markers_view dk_range_markers_view_make(void)
{
    return (dk_range_markers_view){.size = (uint32_t)sizeof(dk_range_markers_view)};
}

/** The measurements of the range markers. Get the stock values with `dk_range_markers_style_stock`, change the fields that you need, and give the struct to `dk_range_markers_draw`. */
typedef struct dk_range_markers_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_range_markers_style_stock` sets it; do not change it */
    /** the width and height of the flag (`flag_w`, `flag_h`), and of the dark window in it (`window_w`, `window_h`) */
    int32_t flag_w, flag_h, window_w, window_h;
    int32_t dot_pitch; /**< the rows from one dot to the next on the dotted line */
    int32_t halo;      /**< the clear pixels around each mark */
    /** the width and height of the arrow of a marker outside the window */
    int32_t arrow_w, arrow_h;
    /** PROTOTYPE: not 0: the flag is a box with a window; 0: a small triangle that points into the loop */
    int32_t boxed;
} dk_range_markers_style;

/**
 * Returns the style of the stock markers.
 * @return the style
 */
static inline dk_range_markers_style dk_range_markers_style_stock(void)
{
    return (dk_range_markers_style){(uint32_t)sizeof(dk_range_markers_style),
                                    DK_RANGE_FLAG_W,
                                    DK_RANGE_FLAG_H,
                                    DK_RANGE_WINDOW_W,
                                    DK_RANGE_WINDOW_H,
                                    DK_RANGE_DOT_PITCH,
                                    DK_RANGE_HALO,
                                    DK_RANGE_ARROW_W,
                                    DK_RANGE_ARROW_H,
                                    0};
}

/**
 * Draws the markers over the box `c`.
 * @param c the box of the plot; NULL or a canvas without a `fill_rect` call draws nothing
 * @param view the window and the two frames; NULL draws nothing
 * @param style the measurements; NULL for the stock style. When the `size` of the view or the style is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.6
 */
void dk_range_markers_draw(const dk_canvas *c, const dk_range_markers_view *view,
                           const dk_range_markers_style *style);
#endif
