/* Scenarios: the DIGIKIT menu as it is today, drawn with design-system components (menu redesign draft, step 3). Screen stories on the whole screen; the data is fixture data. The text
   pages and the module list are the stock compact look; the root menu is the stock settings list. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "menu_screen.h"

enum { CURRENT_MODULES = 9 };

/* the module rows as today's menu spells them: the file stem in capitals, the kind and the size, spaced by pixels in one string */
static const char *const current_modules[CURRENT_MODULES] = {
    "DK-SUPERSAW   MACH   41K",  "DK-WAVETBL   MACH  259K",   "DK-FM4OP     MACH  118K",
    "DK-REVERB     FX     212K", "DK-CHORUS     FX      36K", "DK-DELAY      FX      54K",
    "DK-LFOSHAPE   TOOL   <1K",  "DK-SEQLOG     TOOL   12K",  "DK-TAGMGR     TOOL  1.2M"};
static const uint8_t current_checked[CURRENT_MODULES] = {1, 1, 0, 1, 0, 1, 0, 0, 0};

/* the text pages: read-only rows, no highlight; the page keeps the compact list look (the page vtable itself is not drawn by a component today) */
static void current_text_page(const dk_canvas *screen, const char *title, const char *const *rows,
                              uint32_t count)
{
    const menu_list page = {title, rows, 0, count, 0, MENU_NO_SELECTION, 0, 0};
    menu_list_draw(screen, &page);
}

/* DIGIKIT, the stock settings list: its left pane (the settings pane component) and four rows in the 82 column bar */
static void menu_current_root(const dk_canvas *c)
{
    menu_root_draw(c, 0);
}
static void menu_current_about(const dk_canvas *c)
{
    static const char *const rows[8] = {"DIGIKIT 0.1.0",    "RUNTIME 0.18.1", "BOOT: 3 OF 3 OK",
                                        "DK-SUPERSAW - OK", "DK-REVERB - OK", "DK-DELAY - OK",
                                        "FREE 412 KB",      "RAM KEPT: YES"};
    current_text_page(c, "ABOUT", rows, 8);
}
static void menu_current_health(const dk_canvas *c)
{
    static const char *const rows[8] = {"CPU REL 12%",     "DSP LOAD 41%",    "DSP MAX 63%",
                                        "CPU FREE 412K",   "DSP FREE 96K",    "CARD 29.7 GB",
                                        "STORE USED 3.4M", "STORE FREE 25.1G"};
    current_text_page(c, "HEALTH", rows, 8);
}
static void menu_current_memory(const dk_canvas *c)
{
    static const char *const rows[6] = {"ARENA ||||.... 37%", "DSP   |||||||. 82%",
                                        "HEAP  ||...... 21%", "COST  ||||.... 44%",
                                        "MODS  ........ 12",  "FREE  ........ 412 K"};
    current_text_page(c, "MEMORY", rows, 6);
}
/* MODULES: the stock popout list with its check column and the closed RIGHT panel's edge tab; YES toggles a check */
static void menu_current_modules(const dk_canvas *c)
{
    const menu_list list = {"MODULES", current_modules, current_checked, CURRENT_MODULES, 0, 1, 0,
                            1};
    menu_list_draw(c, &list);
}
/* the RIGHT panel of a row: LOAD or UNLOAD, SETTINGS... (a loaded module with a menu) and INFO */
static void menu_current_modules_panel(const dk_canvas *c)
{
    static const char *const items[] = {"UNLOAD", "SETTINGS...", "INFO"};
    const menu_list list = {"MODULES", current_modules, current_checked, CURRENT_MODULES, 0, 1, 0,
                            1};
    const dk_side_panel_view panel = {DK_PANEL_SIDE_RIGHT, 1, items, 3, 0, 0, 0};
    menu_list_draw(c, &list);
    dk_side_panel_draw(c, &panel, 0);
}
/* pending changes: `-` selected but not loaded, `~` loaded but will unload (UNLOADS in place of kind and size). NO then asks the stock dialog APPLY 2 CHANGES? (not drawn here: it is stock) */
static void menu_current_modules_pending(const dk_canvas *c)
{
    static const char *const rows[CURRENT_MODULES] = {
        "  DK-SUPERSAW   MACH   41K",  "~ DK-WAVETBL   UNLOADS",      "  DK-FM4OP     MACH  118K",
        "  DK-REVERB     FX     212K", "- DK-CHORUS     FX      36K", "  DK-DELAY      FX      54K",
        "  DK-LFOSHAPE   TOOL   <1K",  "  DK-SEQLOG     TOOL   12K",  "  DK-TAGMGR     TOOL  1.2M"};
    static const uint8_t checked[CURRENT_MODULES] = {1, 0, 0, 1, 1, 1, 0, 0, 0};
    const menu_list list = {"MODULES", rows, checked, CURRENT_MODULES, 0, 4, 0, 1};
    menu_list_draw(c, &list);
}
/* INFO of a module: name, version, size, the module's own load, the fit and the status, as one text page */
static void menu_current_info(const dk_canvas *c)
{
    static const char *const rows[8] = {"DK-SUPERSAW",   "VERSION 1.2.0", "SIZE 41K",
                                        "DSP 3%",        "CPU 1%",        "FITS",
                                        "STATUS LOADED", "NEEDS DK-OSC"};
    current_text_page(c, "INFO", rows, 8);
}

static const dk_story menu_current_stories[] = {
    {"menu-current-root", menu_current_root, 0,
     "today: DIGIKIT, the stock settings list with its left pane; ABOUT, HEALTH, MEMORY and MODULES (audit 2.1; question 1, stays stock)",
     DK_STORY_SCREEN},
    {"menu-current-about", menu_current_about, 0,
     "today: ABOUT as a text page, rows of text with no highlight, scrolling (audit 2.2; question 1)",
     DK_STORY_SCREEN},
    {"menu-current-health", menu_current_health, 0,
     "today: HEALTH as a text page, figures as text; the page refreshes twice a second (audit 2.3; compare menu-proposed-health)",
     DK_STORY_SCREEN},
    {"menu-current-memory", menu_current_memory, 0,
     "today: MEMORY, one row per pool with a bar spelled in characters (audit 2.4; compare menu-proposed-memory)",
     DK_STORY_SCREEN},
    {"menu-current-modules", menu_current_modules, 0,
     "today: MODULES, the stock popout list: check marks load, NAME KIND SIZE in one text, the RIGHT panel's tab, no left panel (audit 2.5; questions 1, 5, 8)",
     DK_STORY_SCREEN},
    {"menu-current-modules-panel", menu_current_modules_panel, 0,
     "today: the RIGHT panel of a module: UNLOAD or LOAD, SETTINGS..., INFO (audit 2.6)",
     DK_STORY_SCREEN},
    {"menu-current-modules-pending", menu_current_modules_pending, 0,
     "today: pending marks (- will load, ~ will unload); NO opens the stock dialog APPLY 2 CHANGES? (audit 2.5; question 6)",
     DK_STORY_SCREEN},
    {"menu-current-info", menu_current_info, 0,
     "today: INFO as a text page (audit 2.7; compare menu-proposed-info)", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_menu_current(unsigned *count)
{
    *count = (unsigned)(sizeof menu_current_stories / sizeof menu_current_stories[0]);
    return menu_current_stories;
}
