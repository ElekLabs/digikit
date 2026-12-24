/* Stories of the route component (<dk/ui/components/route.h>). The stock shows a route as the words of one settings row; the tags are a digikit choice. */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { BOTH = DK_ROUTE_MASTER | DK_ROUTE_SEND };

/* an effect that allows both routes, once with each route in force, and one that allows the master only: three boxes */
static void route_showcase(const dk_canvas *c)
{
    dk_sub_canvas row[3];
    dk_layout_rows(c, 3, 0, row);
    dk_route_draw(&row[0].canvas, BOTH, DK_ROUTE_MASTER, 0);
    dk_route_draw(&row[1].canvas, BOTH, DK_ROUTE_SEND, 0);
    dk_route_draw(&row[2].canvas, DK_ROUTE_MASTER, DK_ROUTE_MASTER, 0);
}
/* an insert: one route allowed, the master (the effect cannot move) */
static void route_insert(const dk_canvas *c)
{
    dk_route_draw(c, DK_ROUTE_MASTER, DK_ROUTE_MASTER, 0);
}
/* a send only effect: the one tag is the send */
static void route_send_only(const dk_canvas *c)
{
    dk_route_draw(c, DK_ROUTE_SEND, DK_ROUTE_SEND, 0);
}
/* both routes allowed, the master in force */
static void route_both_master(const dk_canvas *c)
{
    dk_route_draw(c, BOTH, DK_ROUTE_MASTER, 0);
}
/* both routes allowed, the send in force */
static void route_both_send(const dk_canvas *c)
{
    dk_route_draw(c, BOTH, DK_ROUTE_SEND, 0);
}
/* both routes allowed, none in force: two outlines */
static void route_both_none(const dk_canvas *c)
{
    dk_route_draw(c, BOTH, 0, 0);
}
/* no route allowed: nothing is drawn */
static void route_none(const dk_canvas *c)
{
    dk_route_draw(c, 0, DK_ROUTE_MASTER, 0);
}
/* a box narrower than the tags: they start at the left edge and are cut at the right (an edge case that clips on purpose) */
static void route_narrow(const dk_canvas *c)
{
    dk_sub_canvas narrow = dk_canvas_sub(c, 0, 0, 36, (int32_t)c->height);
    dk_route_draw(&narrow.canvas, BOTH, DK_ROUTE_MASTER, 0);
}
/* the style: the words of an insert and a send effect in other text, a taller tag */
static void route_style(const dk_canvas *c)
{
    dk_route_style style = dk_route_style_stock();
    style.master = "INSERT";
    style.height = 9;
    style.text_y = 1;
    dk_route_draw(c, BOTH, DK_ROUTE_SEND, &style);
}

static const dk_story route_stories[] = {
    {"route-showcase", route_showcase, 0,
     "the route tags in three boxes: both routes with the master in force, both with the send in force, and the master only",
     DK_STORY_PAGE},
    {"route-insert", route_insert, 0, "one route allowed, the master: one inverted tag",
     DK_STORY_PAGE},
    {"route-send-only", route_send_only, 0, "a send only effect: the one tag is the send",
     DK_STORY_PAGE},
    {"route-both-master", route_both_master, 0,
     "both routes allowed, the master in force: its tag inverted, the send's an outline",
     DK_STORY_PAGE},
    {"route-both-send", route_both_send, 0,
     "both routes allowed, the send in force: its tag inverted, the master's an outline",
     DK_STORY_PAGE},
    {"route-both-none", route_both_none, 0, "both routes allowed and none in force: two outlines",
     DK_STORY_PAGE},
    {"route-none", route_none, 0, "no route allowed: nothing is drawn", DK_STORY_PAGE},
    {"route-narrow", route_narrow, 0,
     "a box 36 columns wide, narrower than the tags: they start at its left edge and are cut at its right",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"route-style", route_style, 0, "a style: other words and taller tags", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_route(unsigned *count)
{
    *count = (unsigned)(sizeof route_stories / sizeof route_stories[0]);
    return route_stories;
}
