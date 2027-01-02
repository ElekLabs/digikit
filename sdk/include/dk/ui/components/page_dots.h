/**
 * @file dk/ui/components/page_dots.h
 * Page dots are a column of dots that shows the current page of a screen with more than one page.
 *
 * Use them on a paged screen. Give `dk_page_dots_draw` a box at the edge of the screen, the current page and the number of pages. The dots stand in the centre of the box, and the current page is a square.
 *
 * `dk_page_dots_steps_draw` is the second style: a row of squares for the steps of a task, filled up to the present step.
 *
 * Limits: with one page, nothing is drawn. It draws only the pages that fit the height of the box: 9 in a box of 64 rows.
 */
#ifndef DK_UI_COMPONENTS_PAGE_DOTS_H
#define DK_UI_COMPONENTS_PAGE_DOTS_H
/* For maintainers: the stock dots are finding 188 and finding 203 section 7. The drawing is sdk/src/ui/page_dots.c, which the module build links into the module that calls it.
   The step squares are digikit's own; their draw is src/page_dots_steps.c, compiled into whoever uses it. */
#include <dk/platform/canvas.h>
#include <dk/ui/metrics/page_dots.h>

/** The current page and the number of pages of a screen. Set both members yourself. */
typedef struct dk_paging {
    uint32_t page;  /**< the page shown, from 0 */
    uint32_t pages; /**< the number of pages; 2 or more shows the dots */
} dk_paging;

/** The smallest `size` that a `dk_page_dots_style` can have. It never changes. */
enum { DK_PAGE_DOTS_STYLE_SIZE_V1 = 12 };

/** The measurements of the page dots. Get the stock values with `dk_page_dots_style_stock`, change the fields that you need, and give the struct to `dk_page_dots_draw`. */
typedef struct dk_page_dots_style {
    uint32_t
        size; /**< the size of this struct in bytes; `dk_page_dots_style_stock` sets it; do not change it */
    int32_t pitch; /**< the rows from one dot to the next; below 1 draws nothing */
    int32_t width; /**< the width of the column and the side of the square; use an odd number */
} dk_page_dots_style;

/**
 * Returns the style of the stock page dots.
 * @return the style
 */
static inline dk_page_dots_style dk_page_dots_style_stock(void)
{
    return (dk_page_dots_style){(uint32_t)sizeof(dk_page_dots_style), DK_PAGE_DOTS_PITCH,
                                DK_PAGE_DOTS_WIDTH};
}

/**
 * Draws the page dots in the box `c`.
 * @param c the box; the call draws nothing when `c` is NULL or has no `fill_rect` call
 * @param current the current page, from 0; a page that is not drawn shows no square
 * @param count the number of pages
 * @param style the measurements; NULL for the stock style. When `style->size` is too small, the call logs a warning and draws nothing
 * @since runtime 0.20.6
 */
void dk_page_dots_draw(const dk_canvas *c, uint32_t current, uint32_t count,
                       const dk_page_dots_style *style);

/**
 * Returns the style of the step squares: `width` is the side of a square and `pitch` the columns from one square to the next.
 * @return the style
 */
static inline dk_page_dots_style dk_page_dots_style_steps(void)
{
    return (dk_page_dots_style){(uint32_t)sizeof(dk_page_dots_style), DK_PAGE_DOTS_STEP_PITCH,
                                DK_PAGE_DOTS_STEP_SIDE};
}

/**
 * Returns the width of a row of `count` step squares in the stock step style.
 * @param count the number of steps
 * @return the width in pixels; 0 for no steps
 */
static inline int32_t dk_page_dots_steps_width(uint32_t count)
{
    return count ? (int32_t)count * DK_PAGE_DOTS_STEP_PITCH - DK_PAGE_DOTS_STEP_PITCH +
                       DK_PAGE_DOTS_STEP_SIDE
                 : 0;
}

/**
 * Draws the step squares from the top-left pixel of the box `c`. The squares up to `current` are filled; the others are frames.
 * @param c the box; NULL or a canvas without a `fill_rect` or `frame_rect` call draws nothing
 * @param current the present step, from 0
 * @param count the number of steps; 0 draws nothing
 * @param style the measurements; NULL for the step style
 */
void dk_page_dots_steps_draw(const dk_canvas *c, uint32_t current, uint32_t count,
                             const dk_page_dots_style *style);
#endif
