/* Stories of the title bar component (<dk/ui/components/title_bar.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the title strip of a screen with the title centred, as the stock title is */
static void title_bar_showcase(const dk_canvas *c)
{
    dk_sub_canvas title;
    dk_layout_strips(c, &title, 0, 0);
    dk_title_bar_draw(&title.canvas, "SAMPLES", 0);
}
/* no text: the bar only */
static void title_bar_empty(const dk_canvas *c)
{
    dk_sub_canvas title;
    dk_layout_strips(c, &title, 0, 0);
    dk_title_bar_draw(&title.canvas, "", 0);
}
/* a title wider than 120 pixels becomes ".." and its last characters, as the stock title does; what is still wider than the box is cut at its edge */
static void title_bar_long(const dk_canvas *c)
{
    dk_sub_canvas title;
    dk_layout_strips(c, &title, 0, 0);
    dk_title_bar_draw(&title.canvas, "A TITLE MUCH TOO LONG FOR THE BAR", 0);
}
/* the style: a left-aligned text from the text origin, and a taller bar */
static void title_bar_style(const dk_canvas *c)
{
    dk_title_bar_style style = dk_title_bar_style_stock();
    dk_sub_canvas rows[2];
    dk_layout_rows(c, 2, 0, rows);
    style.centred = 0;
    dk_title_bar_draw(&rows[0].canvas, "LEFT", &style);
    style.height = 12;
    style.text_y = 3;
    dk_title_bar_draw(&rows[1].canvas, "TALL", &style);
}

static const dk_story title_bar_stories[] = {
    {"title-bar-showcase", title_bar_showcase, 0,
     "the title strip of a screen: an inverted bar with rounded ends and the text centred, as the stock title",
     DK_STORY_PAGE},
    {"title-bar-empty", title_bar_empty, 0, "no text: the bar only", DK_STORY_PAGE},
    {"title-bar-long", title_bar_long, 0,
     "a title wider than 120 pixels becomes \"..\" and its tail (stock); what is still wider than the box is cut",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"title-bar-style", title_bar_style, 0, "a style: left-aligned text, and a taller bar",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_title_bar(unsigned *count)
{
    *count = (unsigned)(sizeof title_bar_stories / sizeof title_bar_stories[0]);
    return title_bar_stories;
}
