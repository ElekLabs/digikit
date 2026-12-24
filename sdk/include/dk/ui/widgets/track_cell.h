/* <dk/ui/widgets/track_cell.h>: one cell of the track toggle grid (finding 211), as the stock CONTROL ALL CONFIG and COMPRESSOR ROUTING draw it. It fills the box it is given (13 x 13 in the
   stock grid) and shows a label, a number or a short text such as L, R or FX, in one of four states:
   - ON: the label inverted on a lit cell whose four corner pixels stay dark;
   - OFF: the label under a one pixel outline of the same cell, the corners dark;
   - UNAVAILABLE: the round MIDI connector picture in place of the label: the track cannot be switched (stock: a MIDI track, which Control All and the compressor routing leave out);
   - EMPTY: the dotted outline (<dk/ui/widgets/dotted_frame.h>) of a place that holds nothing.
   A cell with a `mark` has a short bar under its label, for a cell the caller tells apart (the track manager: a track with a name). The stock screens draw no bar. UNAVAILABLE and EMPTY cells draw none.
   Display only: the caller owns the state of every cell. A canvas without `glyph` draws no picture for an unavailable cell. */
#ifndef DK_UI_WIDGETS_TRACK_CELL_H
#define DK_UI_WIDGETS_TRACK_CELL_H
#include <dk/design/glyph.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/track_grid.h>
#include <dk/ui/widgets/dotted_frame.h>

/** What a cell shows. */
typedef enum dk_track_cell_state {
    DK_TRACK_CELL_OFF = 0,     /**< the label under an outline */
    DK_TRACK_CELL_ON,          /**< the label inverted on a lit cell */
    DK_TRACK_CELL_UNAVAILABLE, /**< the round MIDI connector picture, no label */
    DK_TRACK_CELL_EMPTY        /**< a dotted outline, no label */
} dk_track_cell_state;

/** One cell as a view: the state and its label. Plain data. */
typedef struct dk_track_cell {
    const char *label;         /**< the text of the cell; NULL for none */
    dk_track_cell_state state; /**< what the cell shows */
    int32_t mark;              /**< nonzero: a bar under the label of an ON or OFF cell */
} dk_track_cell;

/** The measurements inside a cell. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_track_cell_style {
    int32_t text_y; /**< the label's top row in the cell */
    int32_t mark_y; /**< the row of the mark's bar */
    int32_t mark_w; /**< the columns of the bar, centred in the cell */
} dk_track_cell_style;

/**
 * The stock style, from <dk/ui/metrics/track_grid.h>.
 * @return the stock measurements
 */
static inline dk_track_cell_style dk_track_cell_style_stock(void)
{
    dk_track_cell_style s = {DK_TRACK_CELL_TEXT_Y, DK_TRACK_CELL_MARK_Y, DK_TRACK_CELL_MARK_W};
    return s;
}

/**
 * The round connector picture of an unavailable cell: 13 x 13, a ring with four pins, as the stock draws it (finding 211 [D]: read from an emulator frame of a MIDI track).
 * @return the glyph, static and constant
 */
static inline const dk_glyph *dk_track_cell_unavailable_glyph(void)
{
    static const uint32_t columns[13] = {
        0x07000000u, 0x18c00000u, 0x20200000u, 0x42100000u, 0x40900000u, 0x80080000u, 0x80480000u,
        0x80080000u, 0x40900000u, 0x42100000u, 0x20200000u, 0x18c00000u, 0x07000000u};
    static const dk_glyph picture = {
        13, 13, DK_GLYPH_KIND_STATIC, DK_GLYPH_RANGE_NONE, 1, 0, 0, 0, columns, 0, 0};
    return &picture;
}

/**
 * Draws the cell in `c`, which is its box.
 * @param c the box (a cell of the grid of `dk_track_grid_style_stock`); NULL draws nothing
 * @param cell what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_track_cell_draw(const dk_canvas *c, const dk_track_cell *cell,
                                      const dk_track_cell_style *style)
{
    dk_track_cell_style stock;
    int32_t w, h, left;
    if (!c || !cell || !c->fill_rect)
        return;
    if (!style) {
        stock = dk_track_cell_style_stock();
        style = &stock;
    }
    w = (int32_t)c->width;
    h = (int32_t)c->height;
    if (cell->state == DK_TRACK_CELL_EMPTY) {
        dk_dotted_frame_draw(c, 0, 0, w, h);
        return;
    }
    if (cell->state == DK_TRACK_CELL_UNAVAILABLE) {
        if (c->glyph)
            c->glyph(c, dk_track_cell_unavailable_glyph(), 0, 0, 0);
        return;
    }
    if (cell->label && c->text && c->text_width) {
        left = (w - c->text_width(c, cell->label)) / 2;
        c->text(c, left < 0 ? 0 : left, style->text_y, cell->label);
    }
    if (cell->state == DK_TRACK_CELL_ON && c->invert_rect) {
        /* the cell less its four corner pixels: the middle rows whole, the first and last rows without their ends */
        c->invert_rect(c, 1, 0, w - 2, 0);
        c->invert_rect(c, 0, 1, w - 1, h - 2);
        c->invert_rect(c, 1, h - 1, w - 2, h - 1);
    } else if (cell->state == DK_TRACK_CELL_OFF) {
        c->fill_rect(c, 1, 0, w - 2, 0, 1);
        c->fill_rect(c, 1, h - 1, w - 2, h - 1, 1);
        c->fill_rect(c, 0, 1, 0, h - 2, 1);
        c->fill_rect(c, w - 1, 1, w - 1, h - 2, 1);
    }
    /* inverted, so the bar is dark on a lit cell and lit on an outlined one */
    if (cell->mark && style->mark_w > 0 && c->invert_rect) {
        left = (w - style->mark_w) / 2;
        c->invert_rect(c, left, style->mark_y, left + style->mark_w - 1, style->mark_y);
    }
}

#endif
