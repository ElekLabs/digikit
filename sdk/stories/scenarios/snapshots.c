/* Scenario: digikit/snapshots (DIGIKIT > Snapshots): the module's own page and draw (the sources below) with made-up snapshots. A frame is a pure function of the
   page's values. */
#include "../stories.h"
/* the sources name the pragmas of the compiler of the device, whose `optimize` must not reach the files compiled after this one */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunknown-pragmas"
#pragma GCC push_options
#include "../../../modules/tool/digikit/snapshots/src/c/page_line.c"
#include "../../../modules/tool/digikit/snapshots/src/c/page_screen.c"
#pragma GCC pop_options
#pragma GCC diagnostic pop

/* snapshots 1, 2, 3, 5, 9 and 12 hold knobs */
#define SN_SAVED (1u | 2u | 4u | 16u | 256u | 2048u)

#define SN_PAGE(fn, ...)                                                                           \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        static const snapshot_page page = {__VA_ARGS__};                                           \
        page_screen_draw(c, &page);                                                                \
    }
SN_PAGE(sn_on, .cursor = 3, .on = 3, .saved = SN_SAVED, .knobs = {5, 4, 6, 0, 2})
SN_PAGE(sn_empty_slot, .cursor = 4, .on = 3, .saved = SN_SAVED, .knobs = {5, 4, 6, 0, 2})
SN_PAGE(sn_none, .cursor = 1)
SN_PAGE(sn_project, .cursor = 1, .said = "SAVE PROJECT FIRST")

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
