/* <dk/ui/metrics/knob_grid.h>: the stock knob page's cell grid (finding 203 section 7 [V]; finding 188, 189): cells 25 x 25 pixels at a pitch of 26 across and 27 down, a knob box of 17 rows at the top of the cell
   and the label (or value) text from row 19. The one source: the parameter row (<dk/ui/components/param_row.h>) draws with these numbers and the knob grid layout
   (<dk/ui/layout/knob_grid.h>) lays out cells of them. */
#ifndef DK_UI_METRICS_KNOB_GRID_H
#define DK_UI_METRICS_KNOB_GRID_H

enum {
    DK_PARAM_CELL_PITCH = 26, /* from the left edge of one cell to the next */
    DK_PARAM_ROW_PITCH = 27,  /* from the top edge of one row of cells to the next */
    DK_PARAM_CELL_W = 25,     /* the body of a cell: the width of its highlight */
    DK_PARAM_CELL_H =
        25, /* the rows of a cell: knob box, gap and text; every layout position (the row pitch below) follows this */
    DK_PARAM_HIGHLIGHT_H =
        26, /* the rows of a selected cell's highlight: CELL_H and one more, so the descenders (g p q y j) of the value text, drawn one row under the stock highlight, lie inside it (finding 203 section 7 [C]; digikit's choice). Nothing is laid out by it */
    DK_PARAM_ROW_H =
        DK_PARAM_HIGHLIGHT_H, /* the height of the box of a parameter row or a single cell: what a caller sizes it with, so the highlight is not clipped */
    DK_PARAM_KNOB_X =
        3, /* the knob box's left column in the cell's box: x' - 3 is the highlight's left edge (finding 203 section 7) */
    DK_PARAM_KNOB_H = 17, /* the knob box */
    DK_PARAM_KNOB_W = 17, /* the default knob drawn by a cell without a glyph */
    DK_PARAM_TEXT_Y = 19, /* the top row of the text, from the top of the cell */
    DK_PARAM_PAGE_COLS =
        4, /* the stock parameter page: 4 columns of cells (finding 203 section 7 [V]) */
    DK_PARAM_PAGE_ROWS = 2, /* and 2 rows */
    DK_PARAM_PAGE_X =
        -1, /* the first cell's box from the left of the 99 x 53 page canvas, where the stock grid sits (measured on the sample machine's overlay page against the stock pixels) [D] */
    DK_PARAM_PAGE_Y = 0 /* its top row: the 2 rows of cells are 52 of the 53 canvas rows */
};

#endif
