/**
 * @file dk/ui/metrics/track_grid.h
 * These are the measurements of the track grid screen, with rows counted from the top of the screen.
 */
#ifndef DK_UI_METRICS_TRACK_GRID_H
#define DK_UI_METRICS_TRACK_GRID_H

enum {
    DK_TRACK_GRID_COLS = 8,     /**< the number of cells in a row */
    DK_TRACK_GRID_ROWS = 2,     /**< the number of rows of cells */
    DK_TRACK_GRID_CELL_W = 13,  /**< the width of a cell */
    DK_TRACK_GRID_CELL_H = 13,  /**< the height of a cell */
    DK_TRACK_GRID_PITCH_X = 15, /**< the columns from the left edge of one cell to the next */
    DK_TRACK_GRID_PITCH_Y = 16, /**< the rows from the top edge of one row of cells to the next */
    DK_TRACK_GRID_X = 5,        /**< the left column of the first cell */
    DK_TRACK_GRID_Y = 21,       /**< the top row of the first cell */
    DK_TRACK_CELL_TEXT_Y = 3,   /**< the top row of the label in a cell */
    DK_TRACK_CELL_MARK_Y = 10,  /**< the row of the mark in a cell */
    DK_TRACK_CELL_MARK_W = 5,   /**< the width of the mark */
    DK_TRACK_GRID_SUBTITLE_Y = 10, /**< the top row of the subtitle */
    DK_TRACK_GRID_SPAN_Y = 13,     /**< the top row of the label over a group of cells */
    DK_TRACK_GRID_BRACKET_Y = 16,  /**< the top row of the bracket */
    DK_TRACK_GRID_BRACKET_LEFT =
        4, /**< the columns from the left edge of the first cell of a group to the bracket */
    DK_TRACK_GRID_BRACKET_RIGHT =
        5, /**< the columns from the bracket to the right edge of the last cell of a group */
    DK_TRACK_GRID_BRACKET_LEG =
        4, /**< the length of the top line of the bracket on each side of the label */
    DK_TRACK_GRID_DOTS_X = 125,  /**< the left column of the box of the page dots */
    DK_TRACK_GRID_DOTS_Y = 16,   /**< the top row of the box of the page dots */
    DK_TRACK_GRID_DOTS_W = 3,    /**< the width of the box of the page dots */
    DK_TRACK_GRID_DOTS_H = 48,   /**< the height of the box of the page dots */
    DK_TRIG_HINT_X = 38,         /**< the left column of the TRIG hint text */
    DK_TRIG_HINT_Y = 58,         /**< the top row of the TRIG hint text */
    DK_TRIG_HINT_PAD_X = 74,     /**< the left column of the picture of the keys */
    DK_TRIG_HINT_PAD_Y = 59,     /**< the top row of the picture of the keys */
    DK_TRIG_HINT_PAD_COLS = 4,   /**< the number of squares in a row of the picture */
    DK_TRIG_HINT_PAD_ROWS = 2,   /**< the number of rows of squares */
    DK_TRIG_HINT_PAD_SQUARE = 2, /**< the side of a square */
    DK_TRIG_HINT_PAD_PITCH = 3   /**< the pixels from one square to the next */
};

#endif
