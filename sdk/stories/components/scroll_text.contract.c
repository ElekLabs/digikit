/* The contract story of the scrolling text (<dk/ui/components/scroll_text.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a long name in a selected row at the start of its bounce and at its end */
static void scroll_text_contract(const dk_canvas *c)
{
    static const char *name = "KICK DRUM LONG SAMPLE NAME 01";
    static const int32_t steps[2] = {0, 30};
    for (int i = 0; i < 2; i++) {
        dk_sub_canvas row =
            dk_canvas_sub(c, 0, i * DK_LIST_COMPACT_PITCH, DK_PANEL_RIGHT_W, DK_LIST_COMPACT_BAR_H);
        dk_sub_canvas room = dk_canvas_sub(&row.canvas, 1, 0, DK_PANEL_RIGHT_W - 2, 6);
        dk_scroll_text s = dk_scroll_text_make();
        dk_scroll_text_wind(&s, steps[i] * DK_SCROLL_TEXT_STEP_MS);
        dk_scroll_text_advance(&room.canvas, name, &s, 0);
        dk_scroll_text_draw(&room.canvas, name, &s);
        row.canvas.invert_rect(&row.canvas, 0, 0, DK_PANEL_RIGHT_W - 1, DK_LIST_COMPACT_BAR_H - 1);
    }
}

static const dk_story scroll_text_contract_stories[] = {
    {"scroll-text-contract", scroll_text_contract, "scroll_text",
     "a long name in a selected row at the start and at the end of its scroll", DK_STORY_PAGE},
};

const dk_story *dk_stories_components_scroll_text_contract(unsigned *count)
{
    *count =
        (unsigned)(sizeof scroll_text_contract_stories / sizeof scroll_text_contract_stories[0]);
    return scroll_text_contract_stories;
}
