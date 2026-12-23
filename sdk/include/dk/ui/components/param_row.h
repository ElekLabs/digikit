/* <dk/ui/components/param_row.h>: a row of knob cells, drawn on a `dk_canvas` in the digikit style. Each cell is one encoder's control: a knob
   picture, the label under it, and (while the cell is selected) the value text in place of the label. The row has no state of its own and
   gives no input: the caller owns the values and passes the label, the range and the value of every cell on every draw, so a parameter whose
   label and range follow another needs nothing from this component. Hand-written; no firmware assets, no allocation.

   The drawing lives once in the system package (runtime/apps/ui-components/src/param_row.c) and a module reaches it through the imports declared below (a
   module that calls one carries the runtime version that serves it, the `since` of sdk/decl/imports/ui.toml, and an older runtime refuses to load it); the host stories and the host tests compile the same C file. This header keeps the
   style, the cell, the metrics and the constructors. Flashed code never includes it (tools/nx/layercheck/flashed-components.mjs).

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
#include <dk/platform/canvas.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/metrics/knob_grid.h>

enum {
    DK_PARAM_TEXT_MAX = 31, /* the characters of a label or value text that are looked at */
    DK_PARAM_ROW_STYLE_SIZE_V1 =
        12 /* bytes of `dk_param_row_style` in its first version: the smallest `size` the package accepts. Never changes. */
};

/** The measurements inside a parameter cell. Plain data: start from `dk_param_row_style_stock()`, change a field, pass it. It crosses into the system package, so `size` comes first and
 *  every draw reads it once. Growth rule for this struct and every style that crosses into the package: a later runtime may add fields only at the end. The package reads the first `size`
 *  bytes of the caller's struct and takes every field beyond them from the stock style, so a module built against the older, smaller struct keeps working. A `size` below the first
 *  version's size (`DK_PARAM_ROW_STYLE_SIZE_V1`: the struct was not made by its constructor) is refused loudly (logged, nothing drawn; in a hosted build an abort). The other half of the rule
 *  is the version floor: a style that grows must raise the `since` of every import in sdk/decl/imports/runtime.toml that reads it, so a module built with the larger struct is refused at load
 *  by a runtime that would ignore its new fields (the assembly seam test checks the floor). There is no separate `version` field: `size` carries the growth. */
typedef struct dk_param_row_style {
    uint32_t size;  /**< bytes of this struct, written by `dk_param_row_style_stock` */
    int32_t knob_h; /**< rows of the knob box at the top of the cell */
    int32_t text_y; /**< the text's top row in the cell */
} dk_param_row_style;

/**
 * The stock style, from <dk/ui/metrics/knob_grid.h>.
 * @return the stock measurements
 */
static inline dk_param_row_style dk_param_row_style_stock(void)
{
    dk_param_row_style s = {(uint32_t)sizeof(dk_param_row_style), DK_PARAM_KNOB_H, DK_PARAM_TEXT_Y};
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

/** One cell of a row; see `struct dk_param_cell`. */
typedef struct dk_param_cell dk_param_cell;
/**
 * One cell of a row: what the caller shows for one encoder. The caller owns the strings and the glyph; the cell only points to them.
 * Make a cell with `dk_param_cell_make` so that no member holds stack garbage.
 */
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
 * characters are looked at. An import of the system package.
 * @param c the box
 * @param y the text's top row
 * @param text the text; NULL draws nothing
 */
void dk_param_text(const dk_canvas *c, int32_t y, const char *text);

/**
 * One cell, drawn in `c`, which is its box, with a knob picture of the caller's own (`picture`) in place of the cell's glyph and the default knob. A box shorter than
 * `DK_PARAM_ROW_H` rows would clip the selected cell's highlight: hosted builds (without NDEBUG) abort on it; a module on the device is built freestanding, where the box height is a
 * compile-time fact of its page and is covered by its host page test. An import of the system package.
 * @param c the cell's box (a cell of `dk_layout_grid` over `dk_knob_grid`)
 * @param cell what to show; NULL draws nothing
 * @param picture draws the knob box; NULL for the glyph or the default knob
 * @param picture_arg passed to `picture`
 * @param knob the default knob of a cell with no glyph, or NULL for none
 * @param style the measurements, made by `dk_param_row_style_stock`; NULL for the stock style
 */
void dk_param_cell_draw_picture(const dk_canvas *c, const dk_param_cell *cell,
                                dk_param_picture_fn *picture, const void *picture_arg,
                                const dk_glyph *knob, const dk_param_row_style *style);

/**
 * One cell, drawn in `c`, which is its box. An import of the system package.
 * @param c the cell's box (a cell of `dk_layout_grid` over `dk_knob_grid`)
 * @param cell what to show; NULL draws nothing
 * @param knob the default knob of a cell with no glyph, or NULL for none
 * @param style the measurements, made by `dk_param_row_style_stock`; NULL for the stock style
 */
void dk_param_cell_draw(const dk_canvas *c, const dk_param_cell *cell, const dk_glyph *knob,
                        const dk_param_row_style *style);

/**
 * `n` cells in a row across `c`, in the boxes of the knob grid. An import of the system package.
 * @param c the box of the row; cell k starts at k * DK_PARAM_CELL_PITCH
 * @param cells `n` cells
 * @param n the number of cells
 * @param knob the default knob of the cells with no glyph, or NULL for none
 * @param style the measurements, made by `dk_param_row_style_stock`; NULL for the stock style
 */
void dk_param_row_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                       const dk_glyph *knob, const dk_param_row_style *style);

#endif
