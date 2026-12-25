/* <dk/ui/widgets/range_markers.h>: the START and END lines of a range over a frame window, with their flags, the arrows of a marker outside the window and the rail between them. It knows no
   sample: it takes a `dk_frame_window` (<dk/sample/frame_window.h>) and two frames, and draws over what is there in the box it is given, all clear-haloed so they read over a loud waveform.
   A marker is a line over the full height, solid when it is the active one and dotted (the stock slice line) when not, with a flag (START's at the top, hanging left of its line; END's at the
   bottom, hanging right; each flips at the box edge). A marker outside the window is an arrow at that side, pointing outwards, at its flag row. The rail along the bottom joins the markers when END is not before START.
   The caller owns every number; there is no state and no service call. The look is <dk/ui/metrics/range_markers.h>.
   The drawing is the system package's (runtime/apps/ui-components/src/range_markers.c): `dk_range_markers_draw` is an import. */
#ifndef DK_UI_WIDGETS_RANGE_MARKERS_H
#define DK_UI_WIDGETS_RANGE_MARKERS_H
#include <stddef.h>
#include <dk/platform/canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/ui/metrics/range_markers.h>

/** The two markers. */
typedef enum dk_range_mark {
    DK_RANGE_START = 0, /**< the START marker */
    DK_RANGE_END = 1    /**< the END marker */
} dk_range_mark;

/** What the markers show. */
typedef struct dk_range_markers_view {
    uint32_t size;          /**< bytes of this struct, written by `dk_range_markers_view_make` */
    dk_frame_window window; /**< the visible frames and the box's columns */
    uint32_t start_frame;   /**< the START marker */
    uint32_t end_frame;     /**< the END marker */
    int32_t
        active; /**< the marker the knob turns, a `dk_range_mark`: its line is solid, the other dotted */
} dk_range_markers_view;

/** The size of the first version of `dk_range_markers_view` and of `dk_range_markers_style`: the least `size` each may have. Never changes. */
enum {
    DK_RANGE_MARKERS_VIEW_SIZE_V1 = offsetof(dk_range_markers_view, active) + sizeof(int32_t),
    DK_RANGE_MARKERS_STYLE_SIZE_V1 = 36
};

/**
 * The one constructor of a markers view: its `size`, and every other field zero. Set the fields after it.
 * @return the view
 */
static inline dk_range_markers_view dk_range_markers_view_make(void)
{
    return (dk_range_markers_view){.size = (uint32_t)sizeof(dk_range_markers_view)};
}

/** The measurements. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_range_markers_style {
    uint32_t size; /**< bytes of this struct, written by `dk_range_markers_style_stock` */
    int32_t flag_w, flag_h, window_w, window_h; /**< the flag and its clear window */
    int32_t dot_pitch;                          /**< the inactive marker's dotted line */
    int32_t halo;                               /**< clear pixels round a mark */
    int32_t arrow_w, arrow_h;                   /**< the arrow of an off-screen marker */
} dk_range_markers_style;

/**
 * The stock style (<dk/ui/metrics/range_markers.h>), with the `size` of this module's struct.
 * @return the stock measurements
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
                                    DK_RANGE_ARROW_H};
}

/**
 * Draws the markers over the canvas box `c`. An import of the system package.
 * @param c the box; NULL or a canvas without `fill_rect` draws nothing
 * @param view the window and the two frames, made by `dk_range_markers_view_make`; NULL draws nothing
 * @param style the measurements, made by `dk_range_markers_style_stock`; NULL for the stock style
 */
void dk_range_markers_draw(const dk_canvas *c, const dk_range_markers_view *view,
                           const dk_range_markers_style *style);
#endif
