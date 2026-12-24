/**
 * @file dk/ui/components/scrollbar.h
 * A scroll bar is the vertical bar beside a list that shows which part of the list you see.
 *
 * Use it when a list has more rows than the screen shows. Give `dk_scrollbar_draw` its box, the first visible row, the number of visible rows and the number of rows. The box is usually the bar strip of `dk_layout_list_area`.
 */
#ifndef DK_UI_COMPONENTS_SCROLLBAR_H
#define DK_UI_COMPONENTS_SCROLLBAR_H
/* For maintainers: the stock scroll bar is finding 203 section 5 and finding 210. The drawing is in runtime/apps/ui-components/src/scrollbar.c, in the system package. */
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/scrollbar.h>

/** The smallest `size` that a `dk_scrollbar_style` can have. It never changes. */
enum { DK_SCROLLBAR_STYLE_SIZE_V1 = 16 };

/** The measurements of a scroll bar. Get the stock values with `dk_scrollbar_style_stock`, change the fields that you need, and give the struct to `dk_scrollbar_draw`. */
typedef struct dk_scrollbar_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_scrollbar_style_stock` sets it; do not change it */
    int32_t width;      /**< the width of the bar, from the left of the box */
    int32_t min_height; /**< a box with fewer rows than this draws nothing */
    int32_t
        when_fits; /**< not 0: a list that fits also shows a bar, with a thumb as tall as the bar; 0: it shows none */
} dk_scrollbar_style;

/**
 * Returns the style of the stock menu scroll bar, 5 columns wide.
 * @return the style
 */
static inline dk_scrollbar_style dk_scrollbar_style_stock(void)
{
    dk_scrollbar_style s = {(uint32_t)sizeof(dk_scrollbar_style), DK_LIST_SCROLL_W,
                            DK_LIST_SCROLL_MIN_H, 0};
    return s;
}

/**
 * Returns the style of the narrow stock scroll bar, 4 columns wide, of the sample, machine and mod destination lists.
 * @return the style
 */
static inline dk_scrollbar_style dk_scrollbar_style_stock_narrow(void)
{
    dk_scrollbar_style s = {(uint32_t)sizeof(dk_scrollbar_style), DK_LIST_SCROLL_W_NARROW,
                            DK_LIST_SCROLL_MIN_H, 0};
    return s;
}

/**
 * Draws the scroll bar in the box `c`, over the full height. When the list fits (`count` is not above `visible`), it draws nothing, unless `style->when_fits` is set.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect` or `frame_rect` call
 * @param offset the first visible row; a value after the last page counts as the last page
 * @param visible the number of rows that fit on the screen
 * @param count the number of rows of the list
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.4
 */
void dk_scrollbar_draw(const dk_canvas *c, uint32_t offset, uint32_t visible, uint32_t count,
                       const dk_scrollbar_style *style);
#endif
