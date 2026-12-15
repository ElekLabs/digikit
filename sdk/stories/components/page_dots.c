/* Stories of the page dots component (<dk/ui/components/page_dots.h>). */
#include <dk/ui.h>
#include "../stories.h"

/* three columns of dots in three equal boxes: the first of four pages, the third of five, and the last of three */
static void page_dots_showcase(const dk_canvas *c)
{
    dk_sub_canvas col[3];
    dk_layout_cols(c, 3, 0, col);
    dk_page_dots_draw(&col[0].canvas, 0, 4, 0);
    dk_page_dots_draw(&col[1].canvas, 2, 5, 0);
    dk_page_dots_draw(&col[2].canvas, 2, 3, 0);
}
/* one page: no dots */
static void page_dots_one(const dk_canvas *c)
{
    dk_page_dots_draw(c, 0, 1, 0);
}
/* more pages than rows: the first ones that fit are drawn */
static void page_dots_huge(const dk_canvas *c)
{
    dk_page_dots_draw(c, 2, 0xffffffffu, 0);
}
/* the current page past the end: dots, no square */
static void page_dots_none_current(const dk_canvas *c)
{
    dk_page_dots_draw(c, 9, 4, 0);
}
/* the style: a closer column of wider squares */
static void page_dots_style(const dk_canvas *c)
{
    dk_page_dots_style style = dk_page_dots_style_stock();
    style.pitch = 5;
    style.width = 1;
    dk_page_dots_draw(c, 1, 6, &style);
}
/* three columns at the boxes of three offset places, as the first contract (boxes offset on purpose) */
static void page_dots_contract(const dk_canvas *c)
{
    dk_sub_canvas a = dk_canvas_sub(c, 29, 0, 3, 53);
    dk_sub_canvas b = dk_canvas_sub(c, 59, 0, 3, 53);
    dk_sub_canvas d = dk_canvas_sub(c, 89, 0, 3, 53);
    dk_page_dots_draw(&a.canvas, 0, 4, 0);
    dk_page_dots_draw(&b.canvas, 2, 5, 0);
    dk_page_dots_draw(&d.canvas, 9, 3, 0);
}

static const dk_story page_dots_stories[] = {
    {"page-dots-showcase", page_dots_showcase, 0, "page dots centred in their boxes: page 1 of 4, page 3 of 5 and page 3 of 3"},
    {"page-dots-one", page_dots_one, 0, "one page draws nothing"},
    {"page-dots-huge", page_dots_huge, 0, "more pages than rows: the first ones that fit are drawn"},
    {"page-dots-none-current", page_dots_none_current, 0, "a current page past the end shows dots and no square"},
    {"page-dots-style", page_dots_style, 0, "a style: a closer column with single-pixel marks"},
    {"page-dots-contract", page_dots_contract, "page_dots", "three columns: first, third and none current (boxes offset on purpose)"},
};

const dk_story *dk_stories_components_page_dots(unsigned *count)
{
    *count = (unsigned)(sizeof page_dots_stories / sizeof page_dots_stories[0]);
    return page_dots_stories;
}
