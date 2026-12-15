/* Stories of the slot widget (<dk/ui/widgets/slot.h>). */
#include <dk/ui.h>
#include "../stories.h"

static void slot_empty(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 0, DK_SLOT_EMPTY);
}
static void slot_ready(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 42, DK_SLOT_READY);
}
static void slot_loading(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 0, DK_SLOT_LOADING);
}
static void slot_missing(const dk_canvas *c)
{
    dk_slot_draw(c, dk_story_glyph("play/slot"), 38, 18, 7, DK_SLOT_MISSING);
}
static void slot_null_glyph(const dk_canvas *c)
{
    c->frame_rect(c, 37, 17, 60, 35, 1);
    dk_slot_draw(c, 0, 38, 18, 42, DK_SLOT_READY);
}
/* every state, one digit and two, and a slot past 99 (clamps) */
static void slot_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("play/slot");
    dk_slot_draw(c, g, 2, 4, 0, DK_SLOT_EMPTY);
    dk_slot_draw(c, g, 38, 4, 5, DK_SLOT_READY);
    dk_slot_draw(c, g, 74, 4, 150, DK_SLOT_READY);
    dk_slot_draw(c, g, 2, 30, 0, DK_SLOT_LOADING);
    dk_slot_draw(c, g, 38, 30, 7, DK_SLOT_MISSING);
}

static const dk_story stories[] = {
    {"slot-empty", slot_empty, 0},           {"slot-ready", slot_ready, 0},
    {"slot-loading", slot_loading, 0},       {"slot-missing", slot_missing, 0},
    {"slot-null-glyph", slot_null_glyph, 0}, {"slot-contract", slot_contract, "slot"},
};

const dk_story *dk_stories_widgets_slot(unsigned *count)
{
    *count = (unsigned)(sizeof stories / sizeof stories[0]);
    return stories;
}
