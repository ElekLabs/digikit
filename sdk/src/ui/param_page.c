/* The parameter page (<dk/ui/components/param_page.h>): a grid of the package's parameter cells. A module that draws it links this. */
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_page.h>
#include <dk/ui/layout/grid.h>
#include <dk/ui/layout/knob_grid.h>
#include "style_load.h"

void dk_param_page_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                        const dk_glyph *knob, const dk_param_page_style *page,
                        const dk_param_row_style *style)
{
    static const dk_param_cell empty = {.state = DK_CELL_EMPTY};
    dk_param_page_style own;
    dk_param_row_style cell_style;
    dk_sub_canvas area;
    dk_grid grid;
    if (!c)
        return;
    own = dk_param_page_style_stock();
    if (page &&
        !dk_ui_style_load(&own, sizeof own, page, DK_PARAM_PAGE_STYLE_SIZE_V1, "param_page_style"))
        return;
    cell_style =
        dk_param_row_style_stock(); /* checked here: a refused style draws no cell, and says so once */
    if (style && !dk_ui_style_load(&cell_style, sizeof cell_style, style,
                                   DK_PARAM_ROW_STYLE_SIZE_V1, "param_row_style"))
        return;
    page = &own;
    if (page->cols < 1)
        return;
    grid = dk_knob_grid(page->cols);
    area = dk_canvas_sub(c, page->x, page->y, (int32_t)c->width - page->x,
                         (int32_t)c->height - page->y);
    for (uint32_t k = 0; k < page->cols * page->rows; k++) {
        dk_sub_canvas cell = dk_layout_grid_cell(&area.canvas, &grid, k);
        dk_param_cell_draw(&cell.canvas, k < n ? &cells[k] : &empty, knob, &cell_style);
    }
}
