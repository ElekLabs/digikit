/* Stories of the canvas text: a specimen of each digikit font, and the measure against the drawn width. */
#include "../stories.h"

static void small_font(const dk_canvas *c)
{
    static const char *lines[] = {"ABCDEFGHIJKLMNOPQRSTUVWX", "YZ abcdefghijklmnopqrstu",
                                  "vwxyz 0123456789 !\"#$%&'()", "*+,-./:;<=>?@[\\]^_`{|}~"};
    for (int i = 0; i < 4; i++)
        c->text_in(c, 0, i * 8, DK_FONT_SMALL, lines[i]);
}
static void large_font(const dk_canvas *c)
{
    static const char *lines[] = {"ABCDEFGHIJKL", "MNOPQRSTUVWX", "YZ0123456789"};
    for (int i = 0; i < 3; i++)
        c->text_in(c, 0, i * 17, DK_FONT_LARGE, lines[i]);
}
/* A box of the measured width under the text: the box and the text end together. */
static void small_measure(const dk_canvas *c)
{
    static const char *words[] = {"TEMPO", "i.l!", "FILTER 12"};
    for (int i = 0; i < 3; i++) {
        int w = c->text_width_in(c, DK_FONT_SMALL, words[i]);
        c->text_in(c, 4, 4 + i * 12, DK_FONT_SMALL, words[i]);
        c->frame_rect(c, 3, 3 + i * 12, 4 + w, 4 + i * 12 + 6, 1);
    }
}

static const dk_story text_stories[] = {
    {"text-small", small_font, 0, "a specimen of the small font", DK_STORY_PAGE},
    {"text-large", large_font, 0, "a specimen of the large font", DK_STORY_PAGE},
    {"text-small-measure", small_measure, 0,
     "a box of the measured width under each text: the box and the text end together",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_foundation_text(unsigned *count)
{
    *count = (unsigned)(sizeof text_stories / sizeof text_stories[0]);
    return text_stories;
}
