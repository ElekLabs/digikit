/* Scenario: the DIGIKIT root. The frames are drawn by the device's own screen (runtime/apps/digikit-menu/src/root_screen.c) over its real rows (RootList, the `dkm_root_*` symbols:
   packages/dkstories/src/menu_story.rs). What is the story's own is the module registry (the names, in load order), safe mode and the cursor. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../../runtime/apps/digikit-menu/src/dkm_browser.h" /* dkm_mem_free */
#include "../../../runtime/apps/digikit-menu/src/dkm_pages.h"
#include "../../../runtime/apps/digikit-menu/src/capitals.c"
#include "../../../runtime/apps/digikit-menu/src/root_screen.c"

/* packages/dkstories/src/menu_story.rs */
extern void menu_story_rows(const char *const *names, uint32_t count);

static void root_row(const void *ctx, uint32_t i, char *out)
{
    dkm_root_row(ctx, i, out);
    capitals(out, ROOT_SCREEN_TEXT, out,
             ROOT_SCREEN_TEXT); /* as the view fills it (pages_view.c) */
}

/* The root over the registry's `names`, `safe` why safe mode is on (or NULL), with the cursor on `cursor`. */
static void root_frame(const dk_canvas *c, const char *const *names, uint32_t count,
                       const char *safe, uint32_t cursor)
{
    menu_story_rows(names, count);
    dkm_root *r = dkm_root_open(safe);
    if (!r)
        return;
    const root_screen page = {dk_story_glyph("brand/logo-medium"),
                              root_row,
                              r,
                              dkm_root_count(r),
                              cursor,
                              dkm_root_line(r)};
    root_screen_draw(c, &page);
    dkm_mem_free((uint8_t *)r);
}

/* in load order, which the menu does not show */
static const char *const root_three[] = {"TRACK MANAGER", "FX ROUTING", "PROJECT MANAGER"};
/* made-up names of 19 characters, the most a module's name has, one in upper case and one with lower case and symbols: the screen shows both in capitals */
static const char *const root_long[] = {"SAMPLE SLICE EDITOR", "Slice_Edit+ (v2) #1", "FX ROUTING"};

#define ROOT_FRAME(name, names, count, safe, cursor)                                               \
    static void name(const dk_canvas *c)                                                           \
    {                                                                                              \
        root_frame(c, names, count, safe, cursor);                                                 \
    }
ROOT_FRAME(menu_root, 0, 0, 0, 3)
ROOT_FRAME(menu_root_safe, 0, 0, "2 BAD BOOTS", 0)
ROOT_FRAME(menu_root_safe_last, 0, 0, "2 BAD BOOTS", 4)
ROOT_FRAME(menu_root_rows_top, root_three, 3, 0, 0)
ROOT_FRAME(menu_root_rows_line, root_three, 3, 0, 3)
ROOT_FRAME(menu_root_rows_first, root_three, 3, 0, 4)
ROOT_FRAME(menu_root_rows_last, root_three, 3, 0, 6)
ROOT_FRAME(menu_root_rows_safe, root_three, 3, "2 BAD BOOTS", 5)
ROOT_FRAME(menu_root_rows_long_cursor, root_long, 3, 0, 5)
ROOT_FRAME(menu_root_rows_long_other, root_long, 3, 0, 6)

static const dk_story menu_root_stories[] = {
    {"menu-root", menu_root, 0, "the DIGIKIT root with no module page: the fixed rows, no line",
     DK_STORY_SCREEN},
    {"menu-root-safe", menu_root_safe, 0,
     "the DIGIKIT root in safe mode: the reason is the first row", DK_STORY_SCREEN},
    {"menu-root-safe-last", menu_root_safe_last, 0,
     "the DIGIKIT root in safe mode, with the cursor on the last row", DK_STORY_SCREEN},
    {"menu-root-rows-top", menu_root_rows_top, 0,
     "the DIGIKIT root with three module rows, the cursor on ABOUT", DK_STORY_SCREEN},
    {"menu-root-rows-line", menu_root_rows_line, 0,
     "the DIGIKIT root: the dotted line above the first module row", DK_STORY_SCREEN},
    {"menu-root-rows-first", menu_root_rows_first, 0,
     "the DIGIKIT root: the cursor on the first module row, by name", DK_STORY_SCREEN},
    {"menu-root-rows-last", menu_root_rows_last, 0,
     "the DIGIKIT root with three module rows, scrolled to the last", DK_STORY_SCREEN},
    {"menu-root-rows-safe", menu_root_rows_safe, 0,
     "the DIGIKIT root in safe mode with module rows", DK_STORY_SCREEN},
    {"menu-root-rows-long-cursor", menu_root_rows_long_cursor, 0,
     "the DIGIKIT root: a module name of 19 characters under the cursor", DK_STORY_SCREEN},
    {"menu-root-rows-long-other", menu_root_rows_long_other, 0,
     "the DIGIKIT root: a module name of 19 characters not under the cursor", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_menu_root(unsigned *count)
{
    *count = (unsigned)(sizeof menu_root_stories / sizeof menu_root_stories[0]);
    return menu_root_stories;
}
