/* Stories of the trig hint widget (<dk/ui/widgets/trig_hint.h>). The hint sits at fixed columns of the screen, so its stories are screen stories. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the stock footer: "TRG 1-16" and the pad of the trig keys, at the bottom of the screen */
static void trig_hint_showcase(const dk_canvas *c)
{
    dk_trig_hint_draw(c, 16, 0);
}
/* twelve tracks: the text names the last key that does something */
static void trig_hint_twelve(const dk_canvas *c)
{
    dk_trig_hint_draw(c, 12, 0);
}
/* a style: the hint moved 20 columns left and 10 rows up */
static void trig_hint_style(const dk_canvas *c)
{
    dk_trig_hint_style style = dk_trig_hint_style_stock();
    style.text_x -= 20;
    style.pad_x -= 20;
    style.text_y -= 10;
    style.pad_y -= 10;
    dk_trig_hint_draw(c, 16, &style);
}

static const dk_story trig_hint_stories[] = {
    {"trig-hint-showcase", trig_hint_showcase, 0,
     "the footer hint of the TRIG keys: the text and the pad of 4 x 2 squares", DK_STORY_SCREEN},
    {"trig-hint-twelve", trig_hint_twelve, 0, "12 tracks: the text ends at TRG 1-12",
     DK_STORY_SCREEN},
    {"trig-hint-style", trig_hint_style, 0,
     "a changed style: the hint 20 columns to the left and 10 rows higher", DK_STORY_SCREEN},
};

const dk_story *dk_stories_widgets_trig_hint(unsigned *count)
{
    *count = (unsigned)(sizeof trig_hint_stories / sizeof trig_hint_stories[0]);
    return trig_hint_stories;
}
