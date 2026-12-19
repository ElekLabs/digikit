/* <dk/ui/components/param_row.h>: a row of knob cells, drawn on a `dk_canvas` in the digikit style. Each cell is one encoder's control: a knob
   picture, the label under it, and (while the cell is selected) the value text in place of the label. The row has no state of its own and
   gives no input: the caller owns the values and passes the label, the range and the value of every cell on every draw, so a parameter whose
   label and range follow another needs nothing from this component. Hand-written; no firmware assets, no allocation.

   The components fill the box they are given. A cell (`dk_param_cell_draw`) is drawn in its own box, the cell of 25 x 26 pixels, `DK_PARAM_ROW_H` high (finding 188, 189; the 26th row holds the descenders of the value text and is inside the highlight, finding 203 section 7): the knob box of
   `style->knob_h` rows at the top, centred across the box, and the label (or value) text from row `style->text_y`, centred and cut to the whole characters that fit the box width. A
   row (`dk_param_row_draw`) lays its cells out in the box with the knob grid of the layout tier (`dk_knob_grid`, <dk/ui/layout/knob_grid.h>: a pitch of 26 pixels), one row; a
   grid of several rows is drawn cell by cell in the boxes of `dk_layout_grid`. Whatever lies outside a box is cut by it.
   - The knob picture is a picture function of the caller's own when the cell is drawn with `dk_param_cell_draw_picture` (a slot, a zoom or a choice icon), else the cell's glyph (`dk_canvas.glyph`, frame from `dk_glyph_frame_at` over value, min and max). A cell with no glyph shows the default knob: the `knob` glyph
     the caller passes (a module names `&dk_glyph_widget_knob`, so the knob is linked into the modules that use it and into no other), drawn by `dk_encoder_draw` at the cell's
     value mapped to 0..127. With no `knob` either, only the text.
   - A selected cell is inverted as a whole (the stock highlight): the cell is drawn first, the inversion last. */
#ifndef DK_UI_COMPONENTS_PARAM_ROW_H
#define DK_UI_COMPONENTS_PARAM_ROW_H
#include <stdint.h>
#if __STDC_HOSTED__ && !defined(NDEBUG)
#include <assert.h>
#endif
#include <dk/platform/canvas.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/widgets/dotted_frame.h>
#include <dk/ui/layout/text_fit.h>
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

/**
 * What a cell shows. The stock cell has these states (finding 203 section 7: an unavailable cell blits the "off" bitmap, a padlock; an empty cell the empty bitmap, a dotted
 * outline). Both pictures are drawn here from the measured shapes (finding 203 section 7 [D], DT2 1.17, DN2 1.12 and, for the outline, ST 1.42).
 */
typedef enum dk_param_cell_state {
    DK_CELL_NORMAL = 0,  /**< the knob picture and the label */
    DK_CELL_UNAVAILABLE, /**< no knob, a padlock in its place; the label stays */
    DK_CELL_EMPTY        /**< the placeholder of a cell with no parameter; nothing else is drawn */
} dk_param_cell_state;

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
    dk_param_cell_state state; /* DK_CELL_NORMAL (0) unless the cell is unavailable or empty */
};

/**
 * A plain cell: a label, a knob glyph and a value in a range, every other field zero (no value text, not selected, normal). The one way to fill a cell field by field on the stack: a
 * `dk_param_cell` declared and then set member by member holds whatever the stack held in the members not set.
 * @param label shown under the knob; NULL for none
 * @param glyph the knob picture; NULL for the default knob
 * @param value the value, in the units of the range
 * @param min the lowest value
 * @param max the highest value
 * @return the cell
 */
static inline dk_param_cell dk_param_cell_make(const char *label, const dk_glyph *glyph,
                                               int32_t value, int32_t min, int32_t max)
{
    dk_param_cell cell = {0};
    cell.label = label;
    cell.glyph = glyph;
    cell.value = value;
    cell.min = min;
    cell.max = max;
    return cell;
}

/** A picture of the caller's own in place of the glyph and the default knob: the widgets that are no value glyph (a sample slot, a choice or a zoom). Called with the cell's knob box and `arg`. */
typedef void dk_param_picture_fn(const dk_canvas *box, const void *arg);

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
    uint32_t n;
    int32_t w;
    if (!text || !c->text || !c->text_width)
        return;
    n = dk_text_append(cut, 0, DK_PARAM_TEXT_MAX, text, DK_PARAM_TEXT_MAX);
    n = dk_text_fit(c, cut, n, (int32_t)c->width);
    if (n == 0)
        return;
    w = c->text_width(c, cut);
    c->text(c, ((int32_t)c->width - w) / 2, y, cut);
}

/* The stock empty cell: the dotted outline (<dk/ui/widgets/dotted_frame.h>) of the knob box, 17 x 17 pixels at DK_PARAM_KNOB_X (finding 203 section 7: measured on DT2 1.17, DN2 1.12 and
   ST 1.42 [D]). */
static inline void dk_param_empty_draw(const dk_canvas *c, int32_t knob_h)
{
    dk_dotted_frame_draw(c, DK_PARAM_KNOB_X, 0, DK_PARAM_KNOB_W, knob_h);
}

/* The stock "off" picture of an unavailable cell: a padlock 9 pixels wide and 10 rows high, 3 rows below the top of the knob box and centred in it (finding 203 section 7 [D], measured
   on DT2 1.17 and DN2 1.12, the same on both). The shackle is 5 pixels on its top row and 1 pixel at each side on the 3 rows under it (the corners clear); the body is 9 x 6 with a
   one-pixel keyhole in two rows. A fixed picture: it does not follow `knob_h`. */
static inline void dk_param_off_draw(const dk_canvas *c)
{
    int32_t x = DK_PARAM_KNOB_X + (DK_PARAM_KNOB_W - 9) / 2, y = 3;
    if (!c->fill_rect)
        return;
    c->fill_rect(c, x + 2, y, x + 6, y, 1);
    c->fill_rect(c, x + 1, y + 1, x + 1, y + 3, 1);
    c->fill_rect(c, x + 7, y + 1, x + 7, y + 3, 1);
    c->fill_rect(c, x, y + 4, x + 8, y + 4, 1);
    c->fill_rect(c, x, y + 5, x, y + 8, 1);
    c->fill_rect(c, x + 8, y + 5, x + 8, y + 8, 1);
    c->fill_rect(c, x, y + 9, x + 8, y + 9, 1);
    c->fill_rect(c, x + 4, y + 6, x + 4, y + 7, 1);
}

/**
 * Refuses a box shorter than `DK_PARAM_ROW_H`, which would clip the selected cell's highlight. Host and story builds (hosted, without NDEBUG) abort on it; a module on
 * the device is built freestanding, where the box height is a compile-time fact of its page and is covered by its host page test.
 * @param c the box a cell or a row is drawn into
 */
static inline void dk_param_box_check(const dk_canvas *c)
{
#if __STDC_HOSTED__ && !defined(NDEBUG)
    assert(c->height >= (uint32_t)DK_PARAM_ROW_H && "a parameter box is DK_PARAM_ROW_H rows high");
#else
    (void)c;
#endif
}

/**
 * One cell, drawn in `c`, which is its box, with a knob picture of the caller's own (`picture`) in place of the cell's glyph and the default knob.
 * @param c the cell's box (a cell of `dk_layout_grid` over `dk_knob_grid`)
 * @param cell what to show; NULL draws nothing
 * @param picture draws the knob box; NULL for the glyph or the default knob
 * @param picture_arg passed to `picture`
 * @param knob the default knob of a cell with no glyph, or NULL for none
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_param_cell_draw_picture(const dk_canvas *c, const dk_param_cell *cell,
                                              dk_param_picture_fn *picture, const void *picture_arg,
                                              const dk_glyph *knob, const dk_param_row_style *style)
{
    dk_param_row_style stock;
    dk_sub_canvas box;
    if (!c || !cell)
        return;
    dk_param_box_check(c);
    if (!style) {
        stock = dk_param_row_style_stock();
        style = &stock;
    }
    box = dk_canvas_sub(c, 0, 0, (int32_t)c->width, style->knob_h);
    if (cell->state == DK_CELL_EMPTY) {
        dk_param_empty_draw(c, style->knob_h);
        return;
    }
    if (cell->state == DK_CELL_UNAVAILABLE) {
        dk_param_off_draw(c);
    } else if (picture) {
        picture(&box.canvas, picture_arg);
    } else if (cell->glyph && c->glyph) {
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
        dk_encoder_draw(&box.canvas, DK_PLACE_CENTER, knob,
                        (uint32_t)((along * 127 + span / 2) / span));
    }
    dk_param_text(c, style->text_y,
                  cell->selected && cell->value_text ? cell->value_text : cell->label);
    if (cell->selected && c->invert_rect)
        c->invert_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1);
}

/**
 * One cell, drawn in `c`, which is its box.
 * @param c the cell's box (a cell of `dk_layout_grid` over `dk_knob_grid`)
 * @param cell what to show; NULL draws nothing
 * @param knob the default knob of a cell with no glyph, or NULL for none
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_param_cell_draw(const dk_canvas *c, const dk_param_cell *cell,
                                      const dk_glyph *knob, const dk_param_row_style *style)
{
    dk_param_cell_draw_picture(c, cell, 0, 0, knob, style);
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
    const dk_grid grid = dk_knob_grid(0);
    dk_param_box_check(c);
    for (uint32_t k = 0; k < n; k++) {
        dk_sub_canvas cell = dk_layout_grid_cell(c, &grid, k);
        dk_param_cell_draw(&cell.canvas, &cells[k], knob, style);
    }
}

#endif
