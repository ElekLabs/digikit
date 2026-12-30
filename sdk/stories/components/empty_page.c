/* Stories of the empty page component (<dk/ui/components/empty_page.h>). */
#include <dk/ui/components/empty_page.h>
#include <dk/ui/ui.h>
#include "../stories.h"

/* words and the hint */
static void empty_page_showcase(const dk_canvas *c)
{
    dk_empty_page_draw(c, 0, "NO ACTIONS", "LEARN");
}
/* words only */
static void empty_page_words(const dk_canvas *c)
{
    dk_empty_page_draw(c, 0, "NO ACTIONS", 0);
}
/* with a picture, the words are lower */
static void empty_page_picture(const dk_canvas *c)
{
    dk_empty_page_draw(c, dk_story_glyph("widget/knob"), "NO ACTIONS", "LEARN");
}

static const dk_story empty_page_stories[] = {
    {"empty-page-showcase", empty_page_showcase, 0, "words in the large font and a hint",
     DK_STORY_SCREEN},
    {"empty-page-words", empty_page_words, 0, "words only", DK_STORY_SCREEN},
    {"empty-page-picture", empty_page_picture, 0, "a picture above the words", DK_STORY_SCREEN},
};

const dk_story *dk_stories_components_empty_page(unsigned *count)
{
    *count = (unsigned)(sizeof empty_page_stories / sizeof empty_page_stories[0]);
    return empty_page_stories;
}
