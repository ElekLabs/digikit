/* <dk/ui/components/param_row.h>: a row of knob cells, drawn on a `dk_canvas` in the digikit style. Each cell is one encoder's control: a knob
   picture, the label under it, and (while the cell is selected) the value text in place of the label. The row has no state of its own and
   gives no input: the caller owns the values and passes the label, the range and the value of every cell on every draw, so a parameter whose
   label and range follow another needs nothing from this component. Hand-written; no firmware assets, no allocation.

   The components fill the box they are given. A cell (`dk_param_cell_draw`) is drawn in its own box, the stock cell of 25 x 25 pixels (finding 188, 189): the knob box of
   `style->knob_h` rows at the top, centred across the box, and the label (or value) text from row `style->text_y`, centred and cut to the whole characters that fit the box width. A
   row (`dk_param_row_draw`) lays its cells out in the box with the knob grid of the layout tier (`dk_layout_knob_cell`, <dk/ui/layout/knob_grid.h>: a pitch of 26 pixels), one row; a
   grid of several rows is drawn cell by cell in the boxes of `dk_layout_knob_grid`. Whatever lies outside a box is cut by it.
   - The knob picture is the cell's glyph (`dk_canvas.glyph`, frame from `dk_glyph_frame_at` over value, min and max). A cell with no glyph shows the default knob: the `knob` glyph
     the caller passes (a module names `&dk_glyph_widget_knob`, so the knob is linked into the modules that use it and into no other), drawn by `dk_encoder_draw` at the cell's
     value mapped to 0..127. With no `knob` either, only the text.
   - A selected cell is inverted as a whole (the stock highlight): the cell is drawn first, the inversion last. */
#ifndef DK_UI_COMPONENTS_PARAM_ROW_H
#define DK_UI_COMPONENTS_PARAM_ROW_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/metrics/knob_grid.h>
#include <dk/ui/widgets/encoder.h>

enum {
    DK_PARAM_TEXT_MAX = 31 /* the characters of a label or value text that are looked at */
};

/** The measurements inside a parameter cell. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_param_row_style {
    int32_t knob_h; /**< rows of the knob box at the top of the cell */
    int32_t text_y; /**< the text's top row in the cell */
} dk_param_row_style;

/**
 * The stock style, from <dk/ui/metrics/knob_grid.h>.
 * @return the stock measurements
 */
static inline dk_param_row_style dk_param_row_style_stock(void)
{
    dk_param_row_style s = {DK_PARAM_KNOB_H, DK_PARAM_TEXT_Y};
    return s;
}

/** One cell of a row: what the caller shows for one encoder. */
typedef struct dk_param_cell dk_param_cell;
struct dk_param_cell {
    const char *label; /* shown under the knob; NULL for none */
    const char *
        value_text; /* shown instead of the label while the cell is selected; NULL keeps the label */
    const dk_glyph *glyph; /* the knob picture; NULL for no knob */
    int32_t value;         /* in the units of the range */
    int32_t min, max;      /* the range of this draw; max <= min counts as a range of one step */
    uint32_t selected;     /* nonzero: the cell is highlighted and shows value_text */
};

/**
 * Draws `text` centred across the box at row `y`, cut to the whole characters that fit (measured with the canvas), so it never reaches the next cell; DK_PARAM_TEXT_MAX
 * characters are looked at.
 * @param c the box
 * @param y the text's top row
 * @param text the text; NULL draws nothing
 */
static inline void dk_param_text(const dk_canvas *c, int32_t y, const char *text)
{
    char cut[DK_PARAM_TEXT_MAX + 1];
    uint32_t n = 0;
    int32_t w;
    if (!text || !c->text || !c->text_width)
        return;
    while (text[n] && n < DK_PARAM_TEXT_MAX) {
        cut[n] = text[n];
        n++;
    }
    cut[n] = 0;
    while (n > 0 && c->text_width(c, cut) > (int32_t)c->width)
        cut[--n] = 0;
    if (n == 0)
        return;
    w = c->text_width(c, cut);
    c->text(c, ((int32_t)c->width - w) / 2, y, cut);
}

/**
 * One cell, drawn in `c`, which is its box.
 * @param c the cell's box (a cell of `dk_layout_knob_grid`)
 * @param cell what to show; NULL draws nothing
 * @param knob the default knob of a cell with no glyph, or NULL for none
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_param_cell_draw(const dk_canvas *c, const dk_param_cell *cell,
                                      const dk_glyph *knob, const dk_param_row_style *style)
{
    dk_param_row_style stock;
    dk_sub_canvas picture;
    if (!c || !cell)
        return;
    if (!style) {
        stock = dk_param_row_style_stock();
        style = &stock;
    }
    picture = dk_canvas_sub(c, 0, 0, (int32_t)c->width, style->knob_h);
    if (cell->glyph && c->glyph) {
        const dk_glyph *g = cell->glyph;
        c->glyph(c, g, dk_glyph_frame_at(g, cell->value, cell->min, cell->max),
                 ((int32_t)c->width - (int32_t)g->w) / 2, (style->knob_h - (int32_t)g->h) / 2);
    } else if (!cell->glyph) {
        int64_t span = (int64_t)cell->max - cell->min, along = (int64_t)cell->value - cell->min;
        if (span < 1)
            span = 1;
        if (along < 0)
            along = 0;
        if (along > span)
            along = span;
        dk_encoder_draw(&picture.canvas, DK_PLACE_CENTER, knob,
                        (uint32_t)((along * 127 + span / 2) / span));
    }
    dk_param_text(c, style->text_y,
                  cell->selected && cell->value_text ? cell->value_text : cell->label);
    if (cell->selected && c->invert_rect)
        c->invert_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1);
}

/**
 * `n` cells in a row across `c`, in the boxes of the knob grid.
 * @param c the box of the row; cell k starts at k * DK_PARAM_CELL_PITCH
 * @param cells `n` cells
 * @param n the number of cells
 * @param knob the default knob of the cells with no glyph, or NULL for none
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_param_row_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                                     const dk_glyph *knob, const dk_param_row_style *style)
{
    for (uint32_t k = 0; k < n; k++) {
        dk_sub_canvas cell = dk_layout_knob_cell(c, 0, k);
        dk_param_cell_draw(&cell.canvas, &cells[k], knob, style);
    }
}

#endif
