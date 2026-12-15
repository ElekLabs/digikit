/* Stories of the hint strip component (<dk/ui/components/hint_strip.h>). */
#include <dk/ui.h>
#include <dk/ui/components/hint_strip.h>
#include "../stories.h"

static void hint_strip_short(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "YES  NO");
}
static void hint_strip_empty(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "");
}
static void hint_strip_long(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "A HINT LINE FAR LONGER THAN THE SCREEN WIDTH ALLOWS");
}
static void hint_strip_contract(const dk_canvas *c)
{
    dk_hint_strip_draw(c, "PLAY: AUDITION  NO: BACK");
}

static const dk_story stories[] = {
    {"hint-strip-short", hint_strip_short, 0},
    {"hint-strip-empty", hint_strip_empty, 0},
    {"hint-strip-long", hint_strip_long, 0},
    {"hint-strip-contract", hint_strip_contract, "hint_strip"},
};

const dk_story *dk_stories_components_hint_strip(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
