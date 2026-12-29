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

/* the plain look: an icon and words at the left, and the step squares in the trailing box */
static void title_bar_plain(const dk_canvas *c)
{
    static const uint32_t frame[5] = {0xf8000000u, 0x88000000u, 0xa8000000u, 0x88000000u,
                                      0xf8000000u};
    static const dk_glyph icon = {5, 5, DK_GLYPH_KIND_STATIC, 0, 1, 0, 0, 0, frame, 0, 0};
    dk_sub_canvas steps =
        dk_title_bar_plain_draw(c, &icon, "STEP 2", dk_page_dots_steps_width(3), 0);
    dk_page_dots_steps_draw(&steps.canvas, 1, 3, 0);
}
/* the plain look over a page: more rows and a dotted line below; words that reach the trailing box are cut before it */
static void title_bar_plain_over(const dk_canvas *c)
{
    const dk_title_bar_plain_style style = dk_title_bar_plain_style_over_page();
    dk_sub_canvas steps = dk_title_bar_plain_draw(c, 0, "A LONG LINE OF WORDS BEFORE THE STEPS",
                                                  dk_page_dots_steps_width(3), &style);
    dk_page_dots_steps_draw(&steps.canvas, 0, 3, 0);
}

static const dk_story title_bar_stories[] = {
    {"title-bar-showcase", title_bar_showcase, 0,
     "the stock style: a lit bar with rounded corners and the title in the centre", DK_STORY_PAGE},
    {"title-bar-empty", title_bar_empty, 0, "an empty title shows the bar only", DK_STORY_PAGE},
    {"title-bar-long", title_bar_long, 0,
     "a title wider than 120 pixels becomes \"..\" and the end of the title",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"title-bar-style", title_bar_style, 0,
     "a changed style: text at the left, and a bar with more rows", DK_STORY_PAGE},
    {"title-bar-plain", title_bar_plain, 0,
     "the plain look: an unlit line with an icon, words and the step squares", DK_STORY_SCREEN},
    {"title-bar-plain-over-page", title_bar_plain_over, 0,
     "over a stock page: a dotted line below, and words cut before the squares",
     DK_STORY_SCREEN | DK_STORY_CUTS_TEXT},
};

const dk_story *dk_stories_components_title_bar(unsigned *count)
{
    *count = (unsigned)(sizeof title_bar_stories / sizeof title_bar_stories[0]);
    return title_bar_stories;
}
