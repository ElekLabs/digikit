/* <dk/ui/components/param_row.h>: a row of knob cells, drawn on a `dk_canvas` in the digikit style. Each cell is one encoder's control: a knob
   picture, the label under it, and (while the cell is selected) the value text in place of the label. The row has no state of its own and
   gives no input: the caller owns the values and passes the label, the range and the value of every cell on every draw, so a parameter whose
   label and range follow another needs nothing from this component. Hand-written; no firmware assets, no allocation.

   Geometry is the stock knob page's cell grid (finding 188, 189): a pitch of 26 pixels from cell to cell, a knob box of 17 rows at the top of the
   cell, the label (or value) text 2 rows under the box, the cell body 25 pixels wide and 25 rows high. `x` and `y` are the top-left pixel of the
   first cell, in canvas coordinates; cell k starts at x + k * DK_PARAM_CELL_PITCH. Whatever lies outside the canvas is clipped by the canvas.
   - The knob picture is the cell's glyph (`dk_canvas.glyph`, frame from `dk_glyph_frame_at` over value, min and max), centred in the box. A cell with
     no glyph shows the default knob: the `knob` glyph the caller passes (a module names `&dk_glyph_widget_knob`, so the knob is linked into
     the modules that use it and into no other), drawn by `dk_encoder_draw` at the cell's value mapped to 0..127. With no `knob` either, only the text.
   - The text is the small font (`dk_canvas.text`), centred under the knob; a text wider than the cell is cut to the whole characters that fit, so it stays in the cell.
   - A selected cell is inverted as a whole (the stock highlight): draw the cell first, the inversion last. */
#ifndef DK_UI_COMPONENTS_PARAM_ROW_H
#define DK_UI_COMPONENTS_PARAM_ROW_H
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/widgets/encoder.h>
#include <dk/ui/metrics/knob_grid.h>

enum {
    DK_PARAM_TEXT_MAX = 31 /* the characters of a label or value text that are looked at */
};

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

/* The text centred in the cell. A text wider than the cell is cut to the whole characters that fit (measured with the canvas), so it never reaches the
   next cell; DK_PARAM_TEXT_MAX characters are looked at. */
static inline void dk_param_text(const dk_canvas *c, int32_t x, int32_t y, const char *text)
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
    while (n > 0 && c->text_width(c, cut) > DK_PARAM_CELL_W)
        cut[--n] = 0;
    if (n == 0)
        return;
    w = c->text_width(c, cut);
    c->text(c, x + (DK_PARAM_CELL_W - w) / 2, y, cut);
}

/* One cell at (x, y). A cell with no glyph draws `knob` (NULL: none) as the encoder widget does, at the value mapped to 0..127. */
static inline void dk_param_cell_draw(const dk_canvas *c, int32_t x, int32_t y,
                                      const dk_param_cell *cell, const dk_glyph *knob)
{
    if (!c || !cell)
        return;
    if (cell->glyph && c->glyph) {
        const dk_glyph *g = cell->glyph;
        c->glyph(c, g, dk_glyph_frame_at(g, cell->value, cell->min, cell->max),
                 x + (DK_PARAM_CELL_W - (int32_t)g->w) / 2,
                 y + (DK_PARAM_KNOB_H - (int32_t)g->h) / 2);
    } else if (!cell->glyph) {
        int64_t span = (int64_t)cell->max - cell->min, along = (int64_t)cell->value - cell->min;
        if (span < 1)
            span = 1;
        if (along < 0)
            along = 0;
        if (along > span)
            along = span;
        dk_encoder_draw(c, knob, x + (DK_PARAM_CELL_W - 17) / 2, y,
                        (uint32_t)((along * 127 + span / 2) / span));
    }
    dk_param_text(c, x, y + DK_PARAM_TEXT_Y,
                  cell->selected && cell->value_text ? cell->value_text : cell->label);
    if (cell->selected && c->invert_rect)
        c->invert_rect(c, x, y, x + DK_PARAM_CELL_W - 1, y + DK_PARAM_CELL_H - 1);
}

/* `n` cells in a row from (x, y); `knob` is the default knob of the cells with no glyph. */
static inline void dk_param_row_draw(const dk_canvas *c, int32_t x, int32_t y,
                                     const dk_param_cell *cells, uint32_t n, const dk_glyph *knob)
{
    for (uint32_t k = 0; k < n; k++)
        dk_param_cell_draw(c, x + (int32_t)k * DK_PARAM_CELL_PITCH, y, &cells[k], knob);
}

#endif
