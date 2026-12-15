/* Stories of the slot widget (<dk/ui/widgets/slot.h>). */
#include <dk/ui.h>
#include "../outline.h"
#include "../stories.h"

/* the four states of a slot in a grid of two rows and two columns: empty, ready, loading and missing */
static void slot_showcase(const dk_canvas *c)
{
    static const dk_slot_state states[4] = {DK_SLOT_EMPTY, DK_SLOT_READY, DK_SLOT_LOADING,
                                            DK_SLOT_MISSING};
    static const uint32_t numbers[4] = {0, 42, 0, 7};
    dk_sub_canvas row[2], cell[2];
    dk_layout_rows(c, 2, 0, row);
    for (unsigned r = 0; r < 2; r++) {
        dk_layout_cols(&row[r].canvas, 2, 0, cell);
        for (unsigned k = 0; k < 2; k++)
            dk_slot_draw(&cell[k].canvas, DK_PLACE_CENTER, dk_story_glyph("play/slot"),
                         numbers[r * 2 + k], states[r * 2 + k], 0);
    }
}
/* a number of one digit and a number past 99 (it clamps) */
static void slot_digits(const dk_canvas *c)
{
    dk_sub_canvas col[2];
    dk_layout_cols(c, 2, 0, col);
    dk_slot_draw(&col[0].canvas, DK_PLACE_CENTER, dk_story_glyph("play/slot"), 5, DK_SLOT_READY, 0);
    dk_slot_draw(&col[1].canvas, DK_PLACE_CENTER, dk_story_glyph("play/slot"), 150, DK_SLOT_READY, 0);
}
/* a NULL glyph draws nothing: the cell is only marked */
static void slot_null_glyph(const dk_canvas *c)
{
    dk_sub_canvas box = dk_layout_place(c, DK_SLOT_WIDTH, DK_SLOT_HEIGHT, DK_ALIGN_CENTER, DK_ALIGN_MIDDLE);
    dk_story_outline(&box, 0);
    dk_slot_draw(&box.canvas, DK_PLACE_CENTER, 0, 42, DK_SLOT_READY, 0);
}
/* every state, one digit and two, and a slot past 99 (clamps) */
static void slot_contract(const dk_canvas *c)
{
    const dk_glyph *g = dk_story_glyph("play/slot");
    dk_sub_canvas row[2], cell[3];
    dk_layout_rows(c, 2, 0, row);
    dk_layout_cols(&row[0].canvas, 3, 0, cell);
    dk_slot_draw(&cell[0].canvas, DK_PLACE_CENTER, g, 0, DK_SLOT_EMPTY, 0);
    dk_slot_draw(&cell[1].canvas, DK_PLACE_CENTER, g, 5, DK_SLOT_READY, 0);
    dk_slot_draw(&cell[2].canvas, DK_PLACE_CENTER, g, 150, DK_SLOT_READY, 0);
    dk_layout_cols(&row[1].canvas, 3, 0, cell);
    dk_slot_draw(&cell[0].canvas, DK_PLACE_CENTER, g, 0, DK_SLOT_LOADING, 0);
    dk_slot_draw(&cell[1].canvas, DK_PLACE_CENTER, g, 7, DK_SLOT_MISSING, 0);
}

static const dk_story slot_stories[] = {
    {"slot-showcase", slot_showcase, 0, "the four states of a slot: empty, ready, loading, missing"},
    {"slot-digits", slot_digits, 0, "one digit, and a slot number past 99 that clamps"},
    {"slot-null-glyph", slot_null_glyph, 0, "a NULL glyph draws nothing: only the cell is marked"},
    {"slot-contract", slot_contract, "slot", "every state, one digit and two, and a slot past 99"},
};

const dk_story *dk_stories_widgets_slot(unsigned *count)
{
    *count = (unsigned)(sizeof slot_stories / sizeof slot_stories[0]);
    return slot_stories;
}
