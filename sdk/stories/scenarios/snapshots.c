/* Scenario: digikit/snapshots (DIGIKIT > Snapshots): the module's own draw with made-up snapshots. A frame is a pure function of the values of the screen. */
#include "../stories.h"
/* the sources name the pragmas of the compiler of the device, whose `optimize` must not reach the files compiled after this one */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunknown-pragmas"
#pragma GCC push_options
#include "../../../modules/tool/digikit/snapshots/src/c/page_screen.c"
#pragma GCC pop_options
#pragma GCC diagnostic pop

/* snapshots 1, 2, 3, 5, 9 and 12 hold knobs */
#define SN_SAVED (1u | 2u | 4u | 16u | 256u | 2048u)

#define SN_PAGE(fn, ...)                                                                           \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        static const page_screen screen = {__VA_ARGS__};                                           \
        page_screen_draw(c, &screen);                                                              \
    }
SN_PAGE(sn_on, 3, 3, SN_SAVED, "3: 6 KNOBS, ON")
SN_PAGE(sn_empty_slot, 4, 3, SN_SAVED, "4: EMPTY")
SN_PAGE(sn_none, 1, 0, 0, "NO SNAPSHOTS")
SN_PAGE(sn_project, 1, 0, 0, "SAVE PROJECT FIRST")

static const dk_story sn_stories[] = {
    {"snapshots-page", sn_on, 0, "3 is on in this pattern; a dotted place is empty",
     DK_STORY_SCREEN},
    {"snapshots-page-empty-slot", sn_empty_slot, 0, "the cursor on an empty one", DK_STORY_SCREEN},
    {"snapshots-page-none", sn_none, 0, "no snapshot yet", DK_STORY_SCREEN},
    {"snapshots-refuse-project", sn_project, 0, "the project was never saved", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_snapshots(unsigned *count)
{
    *count = (unsigned)(sizeof sn_stories / sizeof sn_stories[0]);
    return sn_stories;
}
