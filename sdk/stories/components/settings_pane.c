/* Stories of the settings pane component (<dk/ui/components/settings_pane.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the pane's box on the left of the page, as the stock settings list gives it */
static dk_sub_canvas pane_box(const dk_canvas *c)
{
    return dk_canvas_sub(c, 0, 0, DK_SETTINGS_PANE_W, (int32_t)c->height);
}

/* the stock settings list: the pane and, beside it, four rows of the stock settings style, the last selected */
static void settings_pane_showcase(const dk_canvas *c)
{
    static const char *const rows[4] = {"ABOUT", "HEALTH", "MEMORY", "MODULES"};
    const dk_selection_row_style settings = dk_selection_row_style_stock();
    dk_sub_canvas pane = pane_box(c),
                  bar = dk_layout_inset(
                      c, DK_SETTINGS_PANE_W, 0,
                      (int32_t)c->width - DK_SETTINGS_PANE_W - DK_LIST_SETTINGS_BAR_W, 0),
                  row[4];
    dk_layout_list_rows(&bar.canvas, settings.pitch, 4, row);
    dk_settings_pane_draw(&pane.canvas, "DIGIKIT", 0);
    for (unsigned i = 0; i < 4; i++)
        dk_selection_row_draw(&row[i].canvas, 0, rows[i], i == 3, &settings);
}
/* the pane with an icon: at the bottom left, where the stock blits the menu's icon */
static void settings_pane_icon(const dk_canvas *c)
{
    dk_settings_pane_style style = dk_settings_pane_style_stock();
    dk_sub_canvas pane = pane_box(c);
    style.icon = dk_story_glyph("brand/logo-small");
    dk_settings_pane_draw(&pane.canvas, "DIGIKIT", &style);
}
/* a title wider than the pane is cut at the pane's edge (no ellipsis) */
static void settings_pane_long(const dk_canvas *c)
{
    dk_sub_canvas pane = pane_box(c);
    dk_settings_pane_draw(&pane.canvas, "A TITLE TOO LONG FOR THE PANE", 0);
}
/* no title: nothing at all, not even the rule */
static void settings_pane_empty(const dk_canvas *c)
{
    dk_sub_canvas pane = pane_box(c);
    dk_settings_pane_draw(&pane.canvas, "", 0);
}

static const dk_story settings_pane_stories[] = {
    {"settings-pane-showcase", settings_pane_showcase, 0,
     "the stock settings list: the title at column 3 over a rule on row 11, the rows in the 82 column bar beside it",
     DK_STORY_SCREEN},
    {"settings-pane-icon", settings_pane_icon, 0,
     "the pane with the menu's icon at the bottom left, 1 column in and 1 row up (the stock blit at 1, 1 from the bottom)",
     DK_STORY_SCREEN},
    {"settings-pane-long", settings_pane_long, 0,
     "a title wider than the pane is cut at the pane's edge", DK_STORY_PAGE | DK_STORY_CUTS_TEXT},
    {"settings-pane-empty", settings_pane_empty, 0,
     "no title: nothing is drawn, not even the rule (the stock shows the pane only for a title)",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_settings_pane(unsigned *count)
{
    *count = (unsigned)(sizeof settings_pane_stories / sizeof settings_pane_stories[0]);
    return settings_pane_stories;
}
