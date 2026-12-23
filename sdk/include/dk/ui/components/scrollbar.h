/* <dk/ui/components/scrollbar.h>: a vertical scroll bar of the lists, as the stock firmware draws it (finding 203 section 5 [V]). It fills the height of the box it is given, `style->width`
   (stock 5) columns wide from its left edge: the strip is cleared, the inner columns are a dithered track (a checkerboard, the first inner column lit on the rows an even number above the
   bottom), and the thumb is a rectangle of the full width, cleared and outlined. `offset` is the first visible row, `visible` the rows that fit and `count` the rows in all. Nothing is
   drawn when `count` is not above `visible` (nothing to scroll; with `style->when_fits` the thumb is then the whole strip with no bottom edge, as the preset browser draws it, finding 210), or the box is lower than `style->min_height` (stock 3). The thumb is `visible / count` of the strip and sits at `offset /
   count`, both rounded half up, with no minimum: a thumb that rounds to 0 rows draws 2, one of 1 row draws 1; an `offset` past the last page uses the last one. The box is the bar strip of
   `dk_layout_list_area` (<dk/ui/layout/list_area.h>). */
#ifndef DK_UI_COMPONENTS_SCROLLBAR_H
#define DK_UI_COMPONENTS_SCROLLBAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/scrollbar.h>

/** The measurements inside a scroll bar. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_scrollbar_style {
    int32_t width;      /**< columns of the bar, from the left of the box */
    int32_t min_height; /**< a box lower than this draws nothing */
    int32_t
        when_fits; /**< nonzero: a list that fits still draws its bar, the thumb as tall as the strip (the preset browser); 0 draws nothing then (the menus) */
} dk_scrollbar_style;

/**
 * The stock style, from <dk/ui/metrics/scrollbar.h>.
 * @return the stock measurements
 */
static inline dk_scrollbar_style dk_scrollbar_style_stock(void)
{
    dk_scrollbar_style s = {DK_LIST_SCROLL_W, DK_LIST_SCROLL_MIN_H, 0};
    return s;
}

/**
 * The stock style of the sample, machine and mod destination lists: a strip of 4 columns (two of dithered track), from <dk/ui/metrics/scrollbar.h>.
 * @return the stock measurements
 */
static inline dk_scrollbar_style dk_scrollbar_style_stock_narrow(void)
{
    dk_scrollbar_style s = {DK_LIST_SCROLL_W_NARROW, DK_LIST_SCROLL_MIN_H, 0};
    return s;
}

/**
 * Draws the scroll bar in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param offset the first visible row; past the last page it uses the last one
 * @param visible the rows that fit
 * @param count the rows in all
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_scrollbar_draw(const dk_canvas *c, uint32_t offset, uint32_t visible,
                                     uint32_t count, const dk_scrollbar_style *style)
{
    dk_scrollbar_style stock;
    uint32_t n, size, top;
    int32_t h, right, x, y;
    if (!c || !c->fill_rect || !c->frame_rect)
        return;
    if (!style) {
        stock = dk_scrollbar_style_stock();
        style = &stock;
    }
    h = (int32_t)c->height;
    if (h < style->min_height || h < 1 || (count <= visible && !style->when_fits))
        return;
    right = style->width - 1;
    c->fill_rect(c, 0, 0, right, h - 1, 0);
    for (x = 1; x < right; x++) /* the track: a checkerboard, flipped for each column */
        for (y = (x & 1) ? 0 : 1; y < h; y += 2)
            c->fill_rect(c, x, h - 1 - y, x, h - 1 - y, 1);
    n = count;
    if (n <= visible) {
        /* the whole strip, as the stock draws it: its box spans one row past the strip, so the bottom edge is not drawn (finding 210 section 3); only the three edges that are */
        c->fill_rect(c, 0, 0, right, h - 1, 0);
        c->fill_rect(c, 0, 0, right, 0, 1);
        c->fill_rect(c, 0, 0, 0, h - 1, 1);
        c->fill_rect(c, right, 0, right, h - 1, 1);
        return;
    }
    if (offset > n - visible)
        offset = n - visible;
    top = (uint32_t)(((uint64_t)n / 2 + (uint64_t)h * offset) / n);
    size = (uint32_t)(((uint64_t)n / 2 + (uint64_t)h * visible) / n);
    if (size == 0)
        size = 2;
    if (top + size > (uint32_t)h)
        size = (uint32_t)h - top;
    c->fill_rect(c, 0, (int32_t)top, right, (int32_t)(top + size - 1), 0);
    c->frame_rect(c, 0, (int32_t)top, right, (int32_t)(top + size - 1), 1);
}
#endif
