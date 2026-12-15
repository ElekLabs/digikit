/* Stories of the hint strip component (<dk/ui/components/hint_strip.h>). The hint strip is digikit's own (the stock UI has none): its style is a digikit choice. */
#include <dk/ui.h>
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
static void hint_strip_contract(const dk_canvas *c)
{
    dk_sub_canvas hint;
    dk_layout_strips(c, 0, 0, &hint);
    dk_hint_strip_draw(&hint.canvas, "PLAY: AUDITION  NO: BACK", 0);
}

static const dk_story hint_strip_stories[] = {
    {"hint-strip-showcase", hint_strip_showcase, 0, "the hint strip at the bottom of a screen: the dotted rule and one centred line"},
    {"hint-strip-empty", hint_strip_empty, 0, "no text: the rule only"},
    {"hint-strip-long", hint_strip_long, 0, "a line wider than the strip starts at its left edge and is cut at the right"},
    {"hint-strip-style", hint_strip_style, 0, "a style: the rule at every fourth pixel"},
    {"hint-strip-contract", hint_strip_contract, "hint_strip", "a hint line of two keys"},
};

const dk_story *dk_stories_components_hint_strip(unsigned *count)
{
    *count = (unsigned)(sizeof hint_strip_stories / sizeof hint_strip_stories[0]);
    return hint_strip_stories;
}
