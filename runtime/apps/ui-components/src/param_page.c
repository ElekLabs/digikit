/* core/ui-components: the parameter page (<dk/ui/components/param_page.h>). Linked into the system package and compiled by the host stories and tests; see param_row.c. */
#include <stdint.h>
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_page.h>
#include <dk/ui/layout/grid.h>
#include <dk/ui/layout/knob_grid.h>
#include "ui_components.h"

void dk_param_page_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                        const dk_glyph *knob, const dk_param_page_style *page,
                        const dk_param_row_style *style)
{
    static const dk_param_cell empty = {.state = DK_CELL_EMPTY};
    dk_param_page_style stock;
    dk_sub_canvas area;
    dk_grid grid;
    if (!c)
        return;
    if (!page) {
        stock = dk_param_page_style_stock();
        page = &stock;
    } else if (!dk_ui_style_ok("param_page_style", page->size, sizeof *page, page->version,
                               DK_PARAM_PAGE_STYLE_VERSION)) {
        return;
    }
    if (page->cols < 1)
        return;
    grid = dk_knob_grid(page->cols);
    area = dk_canvas_sub(c, page->x, page->y, (int32_t)c->width - page->x,
                         (int32_t)c->height - page->y);
    for (uint32_t k = 0; k < page->cols * page->rows; k++) {
        dk_sub_canvas cell = dk_layout_grid_cell(&area.canvas, &grid, k);
        dk_param_cell_draw(&cell.canvas, k < n ? &cells[k] : &empty, knob, style);
    }
}
