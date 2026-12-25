/**
 * @file dk/ui/widgets/track_cell.h
 * A track cell is one cell of the track grid: a number or a short label that shows if a track is on.
 *
 * Use it when you draw your own grid of tracks; `dk_track_grid_draw` draws a full screen of them. Give `dk_track_cell_draw` a box of 13x13 pixels and the state of the cell.
 */
#ifndef DK_UI_WIDGETS_TRACK_CELL_H
#define DK_UI_WIDGETS_TRACK_CELL_H
/* For maintainers: the stock screens are CONTROL ALL CONFIG and COMPRESSOR ROUTING (finding 211). The stock draws no mark. */
#include <dk/design/glyph.h>
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/track_grid.h>
#include <dk/ui/widgets/dotted_frame.h>

/** The state of a track cell. */
typedef enum dk_track_cell_state {
    DK_TRACK_CELL_OFF = 0, /**< off: the label in an outline */
    DK_TRACK_CELL_ON,      /**< on: the label, dark on a lit cell */
    DK_TRACK_CELL_UNAVAILABLE, /**< a track that cannot be switched: a MIDI connector picture, no label */
    DK_TRACK_CELL_EMPTY        /**< a place with no track: a dotted outline, no label */
} dk_track_cell_state;

/** One cell: its state and label. */
typedef struct dk_track_cell {
    const char
        *label; /**< the text of the cell, for example a number, "L" or "FX"; NULL for none */
    dk_track_cell_state state; /**< the state of the cell */
    int32_t
        mark; /**< not 0: a short bar under the label of an on or off cell, to make this track different */
} dk_track_cell;

/** The measurements of a track cell. Get the stock values with `dk_track_cell_style_stock`, change the fields that you need, and give the struct to `dk_track_cell_draw`. */
typedef struct dk_track_cell_style {
    int32_t text_y; /**< the top row of the label in the cell */
    int32_t mark_y; /**< the row of the bar */
    int32_t mark_w; /**< the width of the bar, in the centre of the cell */
} dk_track_cell_style;

/**
 * Returns the style of the stock track cell.
 * @return the style
 */
static inline dk_track_cell_style dk_track_cell_style_stock(void)
{
    dk_track_cell_style s = {DK_TRACK_CELL_TEXT_Y, DK_TRACK_CELL_MARK_Y, DK_TRACK_CELL_MARK_W};
    return s;
}

/**
 * Returns the MIDI connector picture of an unavailable cell, 13x13 pixels.
 * @return the glyph; it is static and never changes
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
 * Draws the cell in the box `c`.
 * @param c the box of the cell; NULL or a canvas without a `fill_rect` call draws nothing
 * @param cell what to show; NULL draws nothing
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_track_cell_draw(const dk_canvas *c, const dk_track_cell *cell,
                                      const dk_track_cell_style *style)
{
    int32_t w, h, left;
    if (!c || !cell || !c->fill_rect)
        return;
    /* by value: GCC on Linux reports a pointer to a local of an `if` block as dangling */
    const dk_track_cell_style s = style ? *style : dk_track_cell_style_stock();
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
        c->text(c, left < 0 ? 0 : left, s.text_y, cell->label);
    }
    if (cell->state == DK_TRACK_CELL_ON && c->invert_rect) {
        /* the cell without its four corner pixels: the middle rows whole, the first and last rows without their ends */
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
    if (cell->mark && s.mark_w > 0 && c->invert_rect) {
        left = (w - s.mark_w) / 2;
        c->invert_rect(c, left, s.mark_y, left + s.mark_w - 1, s.mark_y);
    }
}

#endif
