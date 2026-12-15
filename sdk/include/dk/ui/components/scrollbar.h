/* <dk/ui/components/scrollbar.h>: a vertical scroll bar of the lists. It fills the height of the box it is given, `style->width` (stock 5) columns wide from its left edge: a
   one-pixel frame with a thumb in it (the stock scroll bar's frame and inner fill). `offset` is the first visible row, `visible` the rows that fit and `count` the rows in all. Nothing is
   drawn when `count` is not above `visible` (nothing to scroll), or the box is lower than `style->min_height`. The thumb is `visible / count` of the inside, at least 1 row, and sits
   at `offset / count`; an `offset` past the last page clamps to it. The box is the bar strip of `dk_layout_list_area` (<dk/ui/layout/list_area.h>). */
#ifndef DK_UI_COMPONENTS_SCROLLBAR_H
#define DK_UI_COMPONENTS_SCROLLBAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/scrollbar.h>

/** The measurements inside a scroll bar. Plain data: copy the stock value, change a field, pass it. */
typedef struct dk_scrollbar_style {
    int32_t width;      /**< columns of the bar, from the left of the box */
    int32_t inset;      /**< the frame: the thumb runs this far inside the bar */
    int32_t min_height; /**< a box lower than this draws nothing */
} dk_scrollbar_style;

/**
 * The stock style, from <dk/ui/metrics/scrollbar.h>.
 * @return the stock measurements
 */
static inline dk_scrollbar_style dk_scrollbar_style_stock(void)
{
    dk_scrollbar_style s = {DK_LIST_SCROLL_W, DK_LIST_SCROLL_INSET, DK_LIST_SCROLL_MIN_H};
    return s;
}

/**
 * Draws the scroll bar in `c`, which is its box.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param offset the first visible row; past the last page it clamps to it
 * @param visible the rows that fit
 * @param count the rows in all
 * @param style the measurements; NULL for the stock style
 */
static inline void dk_scrollbar_draw(const dk_canvas *c, uint32_t offset, uint32_t visible,
                                     uint32_t count, const dk_scrollbar_style *style)
{
    dk_scrollbar_style stock;
    uint32_t inner, thumb, top;
    int32_t h, right;
    if (!c || !c->fill_rect || !c->frame_rect)
        return;
    if (!style) {
        stock = dk_scrollbar_style_stock();
        style = &stock;
    }
    h = (int32_t)c->height;
    if (h < style->min_height || h < 2 * style->inset + 1 || count <= visible)
        return;
    right = style->width - 1;
    c->fill_rect(c, 0, 0, right, h - 1, 0);
    c->frame_rect(c, 0, 0, right, h - 1, 1);
    inner = (uint32_t)(h - 2 * style->inset);
    thumb = (uint32_t)(((uint64_t)visible * inner + count / 2) / count);
    if (thumb < 1)
        thumb = 1;
    if (thumb > inner)
        thumb = inner;
    if (offset > count - visible)
        offset = count - visible;
    top = (uint32_t)(((uint64_t)offset * (inner - thumb) + (count - visible) / 2) /
                     (count - visible));
    c->fill_rect(c, style->inset, style->inset + (int32_t)top, right - style->inset,
                 style->inset + (int32_t)top + (int32_t)thumb - 1, 1);
}
#endif
