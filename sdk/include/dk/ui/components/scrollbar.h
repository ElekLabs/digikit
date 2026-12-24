/* <dk/ui/components/scrollbar.h>: a vertical scroll bar of the lists, as the stock firmware draws it (finding 203 section 5 [V]). It fills the height of the box it is given, `style->width`
   (stock 5) columns wide from its left edge: the strip is cleared, the inner columns are a dithered track (a checkerboard, the first inner column lit on the rows an even number above the
   bottom), and the thumb is a rectangle of the full width, cleared and outlined. `offset` is the first visible row, `visible` the rows that fit and `count` the rows in all. Nothing is
   drawn when `count` is not above `visible` (nothing to scroll), or the box is lower than `style->min_height` (stock 3). With `style->when_fits` a list that fits is drawn as the preset browser draws it (finding 210):
   the thumb is the whole strip, outlined, when `count` equals `visible`; with fewer rows it runs off the bottom, so it has no bottom edge. The thumb is `visible / count` of the strip and sits at `offset /
   count`, both rounded half up, with no minimum: a thumb that rounds to 0 rows draws 2, one of 1 row draws 1; an `offset` past the last page uses the last one. The box is the bar strip of
   `dk_layout_list_area` (<dk/ui/layout/list_area.h>). */
#ifndef DK_UI_COMPONENTS_SCROLLBAR_H
#define DK_UI_COMPONENTS_SCROLLBAR_H
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/scrollbar.h>

/** The size of the first version of `dk_scrollbar_style`: the least `size` a style may have. Never changes. */
enum { DK_SCROLLBAR_STYLE_SIZE_V1 = 16 };

/** The measurements inside a scroll bar. Plain data: copy the stock value, change a field, pass it. It crosses into the system package, so `size` comes first (the growth rule is on `dk_param_row_style`). */
typedef struct dk_scrollbar_style {
    uint32_t size;      /**< bytes of this struct, written by `dk_scrollbar_style_stock` */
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
    dk_scrollbar_style s = {(uint32_t)sizeof(dk_scrollbar_style), DK_LIST_SCROLL_W,
                            DK_LIST_SCROLL_MIN_H, 0};
    return s;
}

/**
 * The stock style of the sample, machine and mod destination lists: a strip of 4 columns (two of dithered track), from <dk/ui/metrics/scrollbar.h>.
 * @return the stock measurements
 */
static inline dk_scrollbar_style dk_scrollbar_style_stock_narrow(void)
{
    dk_scrollbar_style s = {(uint32_t)sizeof(dk_scrollbar_style), DK_LIST_SCROLL_W_NARROW,
                            DK_LIST_SCROLL_MIN_H, 0};
    return s;
}

/**
 * Draws the scroll bar in `c`, which is its box. An import of the system package.
 * @param c the box; NULL or a canvas without the calls draws nothing
 * @param offset the first visible row; past the last page it uses the last one
 * @param visible the rows that fit
 * @param count the rows in all
 * @param style the measurements, made by `dk_scrollbar_style_stock`; NULL for the stock style
 */
void dk_scrollbar_draw(const dk_canvas *c, uint32_t offset, uint32_t visible, uint32_t count,
                       const dk_scrollbar_style *style);
#endif
