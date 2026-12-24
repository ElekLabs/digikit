/* <dk/ui/metrics/track_grid.h>: the stock track toggle grid screen (finding 211 [D], measured on DT2 1.17 CONTROL ALL CONFIG and COMPRESSOR ROUTING from the paint code and from emulator frames; the
   rows below count from the top of the 128 x 64 screen, the firmware's y_up rows are 63 - y). 16 cells in 2 rows of 8, each 13 x 13 pixels at a pitch of 15 across and 16 down, the first at
   column 5, row 21; the cell's number (or a short label) centred, 4 rows below the cell's top. Under the title bar a subtitle line; above the first row a span label with an optional
   bracket; at the bottom the hint "TRG 1-16" (the capitals on the last screen row, as the stock) and a 4 x 2 pad of 2 x 2 pixel squares. The page dots sit at the right edge. */
#ifndef DK_UI_METRICS_TRACK_GRID_H
#define DK_UI_METRICS_TRACK_GRID_H

enum {
    DK_TRACK_GRID_COLS = 8, /* cells in a row of the grid */
    DK_TRACK_GRID_ROWS = 2, /* rows of the grid: 16 cells a page */
    DK_TRACK_GRID_CELL_W =
        13, /* the box of a cell: a lit cell is this square less its four corner pixels */
    DK_TRACK_GRID_CELL_H = 13,
    DK_TRACK_GRID_PITCH_X = 15, /* from the left edge of a cell to the next */
    DK_TRACK_GRID_PITCH_Y = 16, /* from the top edge of a row to the next */
    DK_TRACK_GRID_X = 5,        /* the first cell's left column on the screen */
    DK_TRACK_GRID_Y = 21,       /* and its top row */
    DK_TRACK_CELL_TEXT_Y =
        3, /* the label's top row in a cell (capitals on rows 4..8 of the cell) */
    DK_TRACK_CELL_MARK_Y =
        10, /* the row of a cell's mark, one row under the capitals and one over the outline */
    DK_TRACK_CELL_MARK_W = 5, /* the columns of the mark */
    DK_TRACK_GRID_SUBTITLE_Y =
        10, /* the subtitle's top row, centred on the screen (capitals on rows 11..15) */
    DK_TRACK_GRID_SPAN_Y = 13,    /* the span label's top row (capitals on rows 14..18) */
    DK_TRACK_GRID_BRACKET_Y = 16, /* the span bracket's top row: it covers rows 16..18 */
    DK_TRACK_GRID_BRACKET_LEFT =
        4, /* the bracket starts this many columns right of the span's first cell's left edge */
    DK_TRACK_GRID_BRACKET_RIGHT =
        5, /* and ends this many columns left of the last cell's right edge */
    DK_TRACK_GRID_BRACKET_LEG =
        4,                      /* the bracket's top line: the columns on each side of the label */
    DK_TRACK_GRID_DOTS_X = 125, /* the page dots' box: 3 columns at the right edge */
    DK_TRACK_GRID_DOTS_Y =
        16, /* from row 16 to the bottom: the dots' column centres on row 40, pages at rows 33 and 40 */
    DK_TRACK_GRID_DOTS_W = 3,
    DK_TRACK_GRID_DOTS_H = 48,
    DK_TRIG_HINT_X = 38,         /* the hint text's left column on the screen */
    DK_TRIG_HINT_Y = 58,         /* its top row (capitals on rows 59..63) */
    DK_TRIG_HINT_PAD_X = 74,     /* the pad's left column */
    DK_TRIG_HINT_PAD_Y = 59,     /* its top row */
    DK_TRIG_HINT_PAD_COLS = 4,   /* the squares of a row of the pad */
    DK_TRIG_HINT_PAD_ROWS = 2,   /* the rows of the pad */
    DK_TRIG_HINT_PAD_SQUARE = 2, /* a square's side */
    DK_TRIG_HINT_PAD_PITCH = 3   /* from a square to the next, across and down */
};

#endif
