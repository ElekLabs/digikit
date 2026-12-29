/**
 * @file dk/ui/metrics/range_markers.h
 * These are the measurements of the START and END markers of a waveform.
 */
#ifndef DK_UI_METRICS_RANGE_MARKERS_H
#define DK_UI_METRICS_RANGE_MARKERS_H

enum {
    DK_RANGE_FLAG_W = 6,    /**< the width of a flag, with the column of the line */
    DK_RANGE_FLAG_H = 7,    /**< the height of a flag */
    DK_RANGE_WINDOW_W = 4,  /**< the width of the dark window in a flag */
    DK_RANGE_WINDOW_H = 5,  /**< the height of the dark window in a flag */
    DK_RANGE_DOT_PITCH = 2, /**< the rows from one dot to the next on the dotted line */
    DK_RANGE_HALO = 1,      /**< the clear pixels around each mark */
    DK_RANGE_ARROW_W = 3,   /**< the width of the arrow of a marker outside the window */
    DK_RANGE_ARROW_H = 5    /**< the height of the arrow */
};

#endif
