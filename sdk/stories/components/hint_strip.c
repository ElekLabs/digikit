/* Stories of the hint strip component (<dk/ui/components/hint_strip.h>). The hint strip is digikit's own (the stock UI has none): its style is a digikit choice. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the hint strip at the bottom of a screen: the dotted rule and one centred line */
static void hint_strip_showcase(const dk_canvas *c)
{
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    dk_hint_strip_draw(&hint.canvas, "YES  NO", 0);
}
/* no text: the rule only */
static void hint_strip_empty(const dk_canvas *c)
{
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    dk_hint_strip_draw(&hint.canvas, "", 0);
}
/* a line wider than the strip starts at its left edge and is cut at the right */
static void hint_strip_long(const dk_canvas *c)
{
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    dk_hint_strip_draw(&hint.canvas, "A HINT LINE FAR LONGER THAN THE SCREEN WIDTH ALLOWS", 0);
}
/* the style: a dotted rule at every fourth pixel */
static void hint_strip_style(const dk_canvas *c)
{
    dk_hint_strip_style style = dk_hint_strip_style_stock();
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    style.rule_step = 4;
    dk_hint_strip_draw(&hint.canvas, "COARSE RULE", &style);
}

/* no line: two strips in boxes as wide as their texts put one text at each end of the last rows */
static void hint_strip_ends(const dk_canvas *c)
{
    static const char *const text[2] = {"YES: USE", "NO: CANCEL"};
    dk_hint_strip_style style = dk_hint_strip_style_stock();
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    style.rule_step = 0;
    for (int i = 0; i < 2; i++) {
        const int32_t w = hint.canvas.text_width(&hint.canvas, text[i]);
        dk_sub_canvas end =
            dk_canvas_sub(&hint.canvas, i ? (int32_t)hint.canvas.width - w : 0, 0, w, style.height);
        dk_hint_strip_draw(&end.canvas, text[i], &style);
    }
}

static const dk_story hint_strip_stories[] = {
    {"hint-strip-showcase", hint_strip_showcase, 0,
     "the hint strip at the bottom of a screen: a dotted line and one text in the centre",
     DK_STORY_PAGE},
    {"hint-strip-empty", hint_strip_empty, 0, "no text: the dotted line only", DK_STORY_PAGE},
    {"hint-strip-long", hint_strip_long, 0,
     "a text wider than the strip starts at the left edge and is cut at the right edge",
     DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"hint-strip-style", hint_strip_style, 0, "a changed style: a dot on every fourth column",
     DK_STORY_PAGE},
    {"hint-strip-ends", hint_strip_ends, 0, "without the line: one text at each end",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_hint_strip(unsigned *count)
{
    *count = (unsigned)(sizeof hint_strip_stories / sizeof hint_strip_stories[0]);
    return hint_strip_stories;
}
