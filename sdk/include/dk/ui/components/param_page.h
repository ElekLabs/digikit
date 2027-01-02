/**
 * @file dk/ui/components/param_page.h
 * A parameter page is a grid of knob cells, 4 columns by 2 rows, like a parameter page of the stock firmware.
 *
 * Use it when your screen shows more parameters than one row holds. Give `dk_param_page_draw` the cells of the page on each draw. A place with no cell shows a dotted outline.
 */
#ifndef DK_UI_COMPONENTS_PARAM_PAGE_H
#define DK_UI_COMPONENTS_PARAM_PAGE_H
/* For maintainers: the drawing is sdk/src/ui/param_page.c, which the module build links into the module that calls it; the host stories compile the same file. Flashed code never includes this header.
   The stock grid is finding 203 section 7. The growth rule of the style is on `dk_param_row_style` (param_row.h). */
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_row.h>

enum {
    DK_PARAM_PAGE_STYLE_SIZE_V1 =
        20 /**< the smallest `size` that a `dk_param_page_style` can have; it never changes */
};

/** The measurements of the grid of a parameter page. Get the stock values with `dk_param_page_style_stock`, change the fields that you need, and give the struct to `dk_param_page_draw`. */
typedef struct dk_param_page_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_param_page_style_stock` sets it; do not change it */
    uint32_t cols; /**< the number of columns; 0 draws nothing */
    uint32_t rows; /**< the number of rows */
    int32_t x;     /**< the left column of the first cell; it can be negative */
    int32_t y;     /**< the top row of the first cell */
} dk_param_page_style;

/**
 * Returns the style of the stock parameter page: 4 columns by 2 rows, for a page box of 99x53 pixels.
 * @return the style
 */
static inline dk_param_page_style dk_param_page_style_stock(void)
{
    dk_param_page_style s = {(uint32_t)sizeof(dk_param_page_style), DK_PARAM_PAGE_COLS,
                             DK_PARAM_PAGE_ROWS, DK_PARAM_PAGE_X, DK_PARAM_PAGE_Y};
    return s;
}

/**
 * Draws a parameter page in the box `c`: `cols * rows` cells, row by row.
 * @param c the box of the page; NULL draws nothing
 * @param cells the cells of the page
 * @param n the number of cells; a place after them shows a dotted outline, and cells after the grid are not drawn
 * @param knob the default knob for cells with no glyph, or NULL for none
 * @param page the grid; NULL for the stock grid
 * @param style the measurements of a cell; NULL for the stock style. When the `size` of a style is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.2
 */
void dk_param_page_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                        const dk_glyph *knob, const dk_param_page_style *page,
                        const dk_param_row_style *style);

#endif
