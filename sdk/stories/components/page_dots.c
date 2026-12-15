/* Stories of the page dots component (<dk/ui/components/page_dots.h>). */
#include <dk/ui.h>
#include <dk/ui/components/page_dots.h>
#include "../stories.h"

static void page_dots_one(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 0, 1);
}
static void page_dots_first(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 0, 4);
}
static void page_dots_last(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 3, 4);
}
static void page_dots_many(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 26, 3, 6);
}
static void page_dots_none(const dk_canvas *c)
{
    c->frame_rect(c, 88, 4, 94, 50, 1); /* the column's place: nothing inside */
    dk_page_dots_draw(c, 90, 26, 0, 0);
}
/* more pages than rows: the first ones that fit are drawn */
static void page_dots_huge(const dk_canvas *c)
{
    dk_page_dots_draw(c, 90, 32, 2, 0xffffffffu);
}
static void page_dots_contract(const dk_canvas *c)
{
    dk_page_dots_draw(c, 30, 26, 0, 4);
    dk_page_dots_draw(c, 60, 26, 2, 5);
    dk_page_dots_draw(c, 90, 26, 9, 3);
}

static const dk_story stories[] = {
    {"page-dots-one", page_dots_one, 0},
    {"page-dots-first", page_dots_first, 0},
    {"page-dots-last", page_dots_last, 0},
    {"page-dots-many", page_dots_many, 0},
    {"page-dots-none", page_dots_none, 0},
    {"page-dots-huge", page_dots_huge, 0},
    {"page-dots-contract", page_dots_contract, "page_dots"},
};

const dk_story *dk_stories_components_page_dots(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
