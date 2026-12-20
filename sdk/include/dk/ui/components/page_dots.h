/* <dk/ui/components/page_dots.h>: the page dots of the stock screens (finding 188; reference: services/machines native_page/dots.rs): a column of one pixel per page, `style->pitch`
   (7) rows apart, with the current page as a square. The column is centred in the box it is given, across and down. Nothing for `count` of 1 or fewer. A `current` of `count` or more
   shows no square. `count` is capped to the pages that fit the box height (`height / pitch`: 9 in a 64-row box), the first ones, so a huge `count` costs a bounded loop. */
#ifndef DK_UI_COMPONENTS_PAGE_DOTS_H
#define DK_UI_COMPONENTS_PAGE_DOTS_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/page_dots.h>

/** Which page of how many: what a paged screen draws its dots from. The behaviour that owns the paging fills it (`dk_focus_toggle_paging` for the track toggle), the drawing reads it, and a
    module copies nothing between the two. Plain data. */
typedef struct dk_paging {
    uint32_t page;  /**< the page shown, from 0 */
    uint32_t pages; /**< the pages there are; 2 or more shows the dots */
} dk_paging;

/** The measurements inside the page dots. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_page_dots_style {
    int32_t pitch; /**< rows from one dot to the next; at least 1 */
    int32_t width; /**< columns of the dots column, the side of the current page's square; odd */
} dk_page_dots_style;

/**
 * The stock style, from <dk/ui/metrics/page_dots.h>.
 * @return the stock measurements
 */
static inline dk_page_dots_style dk_page_dots_style_stock(void)
{
    dk_page_dots_style s = {DK_PAGE_DOTS_PITCH, DK_PAGE_DOTS_WIDTH};
    return s;
}

/**
 * Draws the page dots in `c`, which is their box.
 * @param c the box; NULL or a canvas without `fill_rect` draws nothing
 * @param current the current page; `count` or more for none
 * @param count the pages; capped to what fits the box
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_page_dots_draw(const dk_canvas *c, uint32_t current, uint32_t count,
                                     const dk_page_dots_style *style)
{
    dk_page_dots_style stock;
    int32_t first, left, side;
    if (!c || !c->fill_rect)
        return;
    if (!style) {
        stock = dk_page_dots_style_stock();
        style = &stock;
    }
    if (style->pitch < 1)
        return;
    if (count > c->height / (uint32_t)style->pitch)
        count = c->height / (uint32_t)style->pitch;
    if (count <= 1)
        return;
    side = style->width / 2;
    left = ((int32_t)c->width - style->width) / 2 + side; /* the dots' column */
    first = (int32_t)c->height / 2 - (int32_t)count * style->pitch / 2;
    for (uint32_t page = 0; page < count; page++) {
        int32_t row = first + style->pitch * (int32_t)page;
        if (page == current)
            c->fill_rect(c, left - side, row - side, left + side, row + side, 1);
        else
            c->fill_rect(c, left, row, left, row, 1);
    }
}
#endif
