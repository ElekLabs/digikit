/* A parameter page of the firmware as a picture of ours, for the stories of what is drawn over one. */
#ifndef DK_STORIES_STOCK_PAGE_H
#define DK_STORIES_STOCK_PAGE_H
#include <dk/ui/ui.h>

#include "../stories.h"

/* the stock parameter page as a picture of ours, at the stock places: header rows 0..9, the left column, the knobs from row 12 */
typedef struct stock_page {
    const char *title;
    const char *label[8];
    int32_t knob[8];
} stock_page;
static const stock_page stock_filter_page = {
    "FILTER (1/2)",
    {"ATK", "DEC", "SUS", "REL", "FREQ", "RESO", "TYPE", "ENV"},
    {10, 70, 100, 40, 86, 30, 0, 90}};
static const stock_page stock_amp_page = {"AMPLITUDE",
                                          {"ATK", "HOLD", "DEC", "OVR", "DEL", "REV", "PAN", "VOL"},
                                          {0, 127, 50, 0, 20, 40, 64, 100}};

static void stock_rounded_invert(const dk_canvas *c, int32_t x0, int32_t y0, int32_t x1, int32_t y1)
{
    c->invert_rect(c, x0, y0, x1, y1);
    c->invert_rect(c, x0, y0, x0, y0);
    c->invert_rect(c, x1, y0, x1, y0);
    c->invert_rect(c, x0, y1, x0, y1);
    c->invert_rect(c, x1, y1, x1, y1);
}

static void stock_centred(const dk_canvas *c, int32_t x, int32_t y, const char *s)
{
    c->text(c, x - c->text_width(c, s) / 2, y, s);
}

static void stock_page_draw(const dk_canvas *c, const stock_page *page, int32_t touched)
{
    c->text(c, 2, 2, "A01");
    stock_rounded_invert(c, 0, 0, 15, 8);
    c->text(c, 21, 2, page->title);
    stock_rounded_invert(c, 18, 0, 127, 8);
    c->frame_rect(c, 0, 13, 18, 35, 1);
    stock_centred(c, 9, 16, "TRK");
    stock_centred(c, 9, 26, "1");
    c->frame_rect(c, 4, 40, 10, 55, 1);
    c->fill_rect(c, 6, 45, 8, 53, 1);
    stock_centred(c, 8, 58, "LEV");
    for (int32_t i = 0; i < 8; i++) {
        dk_sub_canvas box =
            dk_canvas_sub(c, 21 + (i % 4) * DK_PARAM_CELL_PITCH,
                          12 + (i / 4) * (DK_PARAM_ROW_PITCH - 1), DK_PARAM_CELL_W, DK_PARAM_ROW_H);
        dk_param_cell cell = dk_param_cell_make(page->label[i], 0, page->knob[i], 0, 127);
        cell.selected = (uint32_t)(i == touched);
        cell.value_text = "86";
        dk_param_cell_draw(&box.canvas, &cell, dk_story_glyph("widget/knob"), 0);
    }
}

#endif
