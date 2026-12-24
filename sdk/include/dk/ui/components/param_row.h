/**
 * @file dk/ui/components/param_row.h
 * A parameter row is a row of knob cells: a knob picture and a label for each parameter. The selected cell is inverted and shows its value.
 *
 * Use it to draw the parameters of your own screen. Make each cell with `dk_param_cell_make`, then call `dk_param_row_draw`. The row keeps no values, so give all cells on each draw.
 *
 * Limits: a box for cells must be `DK_PARAM_ROW_H` (26) rows high.
 */
#ifndef DK_UI_COMPONENTS_PARAM_ROW_H
#define DK_UI_COMPONENTS_PARAM_ROW_H
/* For maintainers: the drawing is in runtime/apps/ui-components/src/param_row.c, in the system package; the host stories compile the same file. Flashed code never includes this
   header (tools/nx/layercheck/flashed-components.mjs). The cell is finding 188, 189 and 203 section 7.
   Growth rule for this struct and every style that crosses into the package: a later runtime may add fields only at the end. The package reads the first `size` bytes of the
   caller's struct and takes every field beyond them from the stock style, so a module built against the older, smaller struct keeps working. A `size` below the first version's
   size is refused (logged, nothing drawn; in a hosted build an abort). A style that grows must raise the `since` of every import in sdk/decl/imports/runtime.toml that reads it,
   so a module built with the larger struct is refused at load by a runtime that would ignore its new fields (the assembly seam test checks the floor). There is no separate
   `version` field: `size` carries the growth. */
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/metrics/knob_grid.h>

enum {
    DK_PARAM_TEXT_MAX = 31, /**< the most characters that are used of a label or a value text */
    DK_PARAM_ROW_STYLE_SIZE_V1 =
        12 /**< the smallest `size` that a `dk_param_row_style` can have; it never changes */
};

/** The measurements of a parameter cell. Get the stock values with `dk_param_row_style_stock`, change the fields that you need, and give the struct to the draw calls. */
typedef struct dk_param_row_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_param_row_style_stock` sets it; do not change it */
    int32_t knob_h; /**< the rows of the knob picture at the top of the cell */
    int32_t text_y; /**< the top row of the label in the cell */
} dk_param_row_style;

/**
 * Returns the style of the stock parameter cell.
 * @return the style
 */
static inline dk_param_row_style dk_param_row_style_stock(void)
{
    dk_param_row_style s = {(uint32_t)sizeof(dk_param_row_style), DK_KNOB_BOX_H, DK_PARAM_TEXT_Y};
    return s;
}

/** What kind of cell it is. */
typedef enum dk_param_cell_state {
    DK_CELL_NORMAL = 0,  /**< the knob picture and the label */
    DK_CELL_UNAVAILABLE, /**< a padlock in place of the knob; the label stays */
    DK_CELL_EMPTY        /**< a dotted outline only, for a place with no parameter */
} dk_param_cell_state;

/** One cell of a row. */
typedef struct dk_param_cell dk_param_cell;
/**
 * One cell of a row: what to show for one encoder. The cell only points to your strings and glyph.
 * Make it with `dk_param_cell_make`, so that no member has an unknown value.
 */
struct dk_param_cell {
    const char *label; /**< the label under the knob; NULL for none */
    const char *
        value_text; /**< the value text; a selected cell shows it in place of the label. NULL keeps the label */
    const dk_glyph
        *glyph;    /**< the knob picture; NULL for the default knob that the draw call gets */
    int32_t value; /**< the value, in the units of the range */
    int32_t min,
        max; /**< the lowest and highest value; `max` not above `min` counts as a range of one step */
    uint32_t selected;         /**< not 0: the cell is inverted and shows `value_text` */
    dk_param_cell_state state; /**< the kind of cell; `DK_CELL_NORMAL` (0) for a usual cell */
};

/**
 * Returns a cell with a label, a knob picture and a value. The other members are zero: no value text, not selected, a usual cell.
 * @param label the label under the knob; NULL for none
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

/** A function of yours that draws the picture of a cell, in place of a knob. It gets a box as wide as the cell and `knob_h` rows high, and your `arg`. */
typedef void dk_param_picture_fn(const dk_canvas *box, const void *arg);

/**
 * Draws `text` in the centre of the box, at row `y`. The call cuts the text by whole characters to the width of the box. It uses at most `DK_PARAM_TEXT_MAX` characters.
 * @param c the box
 * @param y the top row of the text
 * @param text the text; NULL draws nothing
 * @since runtime 0.20.2
 */
void dk_param_text(const dk_canvas *c, int32_t y, const char *text);

/**
 * Draws one cell in the box `c`, with your own picture in place of the knob.
 * @param c the box of the cell, `DK_PARAM_ROW_H` rows high
 * @param cell what to show; NULL draws nothing
 * @param picture your function that draws the picture; NULL for the glyph of the cell or the default knob
 * @param picture_arg given to `picture`
 * @param knob the default knob for a cell with no glyph, or NULL for none
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.2
 */
void dk_param_cell_draw_picture(const dk_canvas *c, const dk_param_cell *cell,
                                dk_param_picture_fn *picture, const void *picture_arg,
                                const dk_glyph *knob, const dk_param_row_style *style);

/**
 * Draws one cell in the box `c`.
 * @param c the box of the cell, `DK_PARAM_ROW_H` rows high
 * @param cell what to show; NULL draws nothing
 * @param knob the default knob for a cell with no glyph, or NULL for none. Get it with `&dk_glyph_widget_knob`
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.2
 */
void dk_param_cell_draw(const dk_canvas *c, const dk_param_cell *cell, const dk_glyph *knob,
                        const dk_param_row_style *style);

/**
 * Draws `n` cells in a row across the box `c`, 26 pixels from one cell to the next.
 * @param c the box of the row, `DK_PARAM_ROW_H` rows high
 * @param cells the `n` cells
 * @param n the number of cells
 * @param knob the default knob for cells with no glyph, or NULL for none
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.2
 */
void dk_param_row_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                       const dk_glyph *knob, const dk_param_row_style *style);

#endif
