/* core/ui-components: the parameter row and cell (<dk/ui/components/param_row.h>). The drawing lives here once: the system package links this file next to the DIGIKIT menu and serves
   its functions to modules as imports; the host stories and the host tests compile the same file, so the goldens are what the device draws. No state, no allocation. */
#include <stdint.h>
#if __STDC_HOSTED__ && !defined(NDEBUG)
#include <assert.h>
#endif
#include <dk/platform/canvas.h>
#include <dk/ui/components/param_row.h>
#include <dk/ui/layout/knob_grid.h>
#include <dk/ui/layout/text_fit.h>
#include <dk/ui/widgets/dotted_frame.h>
#include <dk/ui/widgets/encoder.h>
#include "ui_components.h"

void dk_param_text(const dk_canvas *c, int32_t y, const char *text)
{
    char cut[DK_PARAM_TEXT_MAX + 1];
    uint32_t n;
    int32_t w;
    if (!text || !c->text || !c->text_width)
        return;
    n = dk_text_fit_append(cut, 0, DK_PARAM_TEXT_MAX, text, DK_PARAM_TEXT_MAX);
    n = dk_text_fit(c, cut, n, (int32_t)c->width);
    dk_text_left_out(text, n);
    if (n == 0)
        return;
    w = c->text_width(c, cut);
    c->text(c, ((int32_t)c->width - w) / 2, y, cut);
}

/* The stock empty cell: the dotted outline (<dk/ui/widgets/dotted_frame.h>) of the knob box, 17 x 17 pixels at DK_KNOB_BOX_X (finding 203 section 7: measured on DT2 1.17, DN2 1.12 and
   ST 1.42 [D]). */
static void empty_draw(const dk_canvas *c, int32_t knob_h)
{
    dk_dotted_frame_draw(c, DK_KNOB_BOX_X, 0, DK_KNOB_BOX_W, knob_h);
}

/* The stock "off" picture of an unavailable cell: a padlock 9 pixels wide and 10 rows high, 3 rows below the top of the knob box and centred in it (finding 203 section 7 [D], measured
   on DT2 1.17 and DN2 1.12, the same on both). The shackle is 5 pixels on its top row and 1 pixel at each side on the 3 rows under it (the corners clear); the body is 9 x 6 with a
   one-pixel keyhole in two rows. A fixed picture: it does not follow `knob_h`. */
static void off_draw(const dk_canvas *c)
{
    int32_t x = DK_KNOB_BOX_X + dk_align_half(DK_KNOB_BOX_W - 9), y = 3;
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

static void box_check(const dk_canvas *c)
{
#if __STDC_HOSTED__ && !defined(NDEBUG)
    assert(c->height >= (uint32_t)DK_PARAM_ROW_H && "a parameter box is DK_PARAM_ROW_H rows high");
#else
    (void)c;
#endif
}

void dk_param_cell_draw_resolved(const dk_canvas *c, const dk_param_cell *cell,
                                 dk_param_picture_fn *picture, const void *picture_arg,
                                 const dk_glyph *knob, const dk_param_row_style *style)
{
    dk_sub_canvas box;
    if (!c || !cell)
        return;
    box_check(c);
    box = dk_canvas_sub(c, 0, 0, (int32_t)c->width, style->knob_h);
    if (cell->state == DK_CELL_EMPTY) {
        empty_draw(c, style->knob_h);
        return;
    }
    if (cell->state == DK_CELL_UNAVAILABLE) {
        off_draw(c);
    } else if (picture) {
        picture(&box.canvas, picture_arg);
    } else if (cell->glyph && c->glyph) {
        const dk_glyph *g = cell->glyph;
        /* the glyph's place in the stock knob box: the same centring as the default knob below */
        dk_sub_canvas knob_box = dk_canvas_sub(c, DK_KNOB_BOX_X, 0, DK_KNOB_BOX_W, style->knob_h);
        dk_sub_canvas at = dk_layout_place(&knob_box.canvas, (int32_t)g->w, (int32_t)g->h,
                                           DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
        c->glyph(c, g, dk_glyph_frame_at(g, cell->value, cell->min, cell->max), knob_box.x + at.x,
                 knob_box.y + at.y);
    } else if (!cell->glyph) {
        int64_t span = (int64_t)cell->max - cell->min, along = (int64_t)cell->value - cell->min;
        if (span < 1)
            span = 1;
        if (along < 0)
            along = 0;
        if (along > span)
            along = span;
        dk_sub_canvas knob_box = dk_canvas_sub(c, DK_KNOB_BOX_X, 0, DK_KNOB_BOX_W, style->knob_h);
        dk_encoder_draw(&knob_box.canvas, DK_PLACE_CENTER, knob,
                        (uint32_t)((along * 127 + span / 2) / span));
    }
    dk_param_text(c, style->text_y,
                  cell->selected && cell->value_text ? cell->value_text : cell->label);
    if (cell->selected && c->invert_rect)
        c->invert_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1);
}

void dk_param_cell_draw_picture(const dk_canvas *c, const dk_param_cell *cell,
                                dk_param_picture_fn *picture, const void *picture_arg,
                                const dk_glyph *knob, const dk_param_row_style *style)
{
    dk_param_row_style own;
    if (dk_ui_row_style_resolve(&own, style))
        dk_param_cell_draw_resolved(c, cell, picture, picture_arg, knob, &own);
}

void dk_param_cell_draw(const dk_canvas *c, const dk_param_cell *cell, const dk_glyph *knob,
                        const dk_param_row_style *style)
{
    dk_param_cell_draw_picture(c, cell, 0, 0, knob, style);
}

void dk_param_row_draw(const dk_canvas *c, const dk_param_cell *cells, uint32_t n,
                       const dk_glyph *knob, const dk_param_row_style *style)
{
    const dk_grid grid = dk_knob_grid(0);
    dk_param_row_style own;
    box_check(c);
    if (!dk_ui_row_style_resolve(&own, style))
        return;
    for (uint32_t k = 0; k < n; k++) {
        dk_sub_canvas cell = dk_layout_grid_cell(c, &grid, k);
        dk_param_cell_draw_resolved(&cell.canvas, &cells[k], 0, 0, knob, &own);
    }
}
