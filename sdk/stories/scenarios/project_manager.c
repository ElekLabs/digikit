/* The project screen of digikit/project-manager (SETTINGS > PROJECT), every state: the device's own draw (project_screen.c) on a view the story fills. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../../modules/tool/digikit/project-manager/src/c/project_fill.h"
#include "../../../modules/tool/digikit/project-manager/src/c/project_screen.c"
#include "../../../modules/tool/digikit/project-manager/src/c/project_text.c"

static void project_facts(const dk_canvas *c, int have, const char *name, uint32_t status)
{
    uint8_t field[PROJECT_NAME_BYTES] = {0};
    for (uint32_t i = 0; i < PROJECT_NAME_BYTES && name[i]; i++)
        field[i] = (uint8_t)name[i];
    project_screen screen;
    char title[PROJECT_LINE_MAX];
    project_fill(&screen, title, have, 0, field, status);
    project_screen_draw(c, &screen);
}
static void project_state(const dk_canvas *c, uint32_t status)
{
    project_facts(c, 1, "LIVE SET 2025", status);
}

static void project_saved(const dk_canvas *c)
{
    project_state(c, PROJECT_STATUS_FILE);
}
static void project_changed(const dk_canvas *c)
{
    project_state(c, PROJECT_STATUS_FILE | PROJECT_STATUS_DIRTY);
}
static void project_busy(const dk_canvas *c)
{
    project_state(c, PROJECT_STATUS_FILE | PROJECT_STATUS_DEFERRED);
}
static void project_ignored(const dk_canvas *c)
{
    project_state(c, PROJECT_STATUS_FILE | PROJECT_STATUS_IGNORED);
}
static void project_no_data(const dk_canvas *c)
{
    project_state(c, 0);
}
static void project_none(const dk_canvas *c)
{
    project_facts(c, 0, "", 0);
}

static const dk_story project_manager_stories[] = {
    {"project-manager-saved", project_saved, 0, "PROJECT: a saved project", DK_STORY_SCREEN},
    {"project-manager-changed", project_changed, 0, "PROJECT: changed and not saved",
     DK_STORY_SCREEN},
    {"project-manager-busy", project_busy, 0,
     "PROJECT: the card is busy, and the save runs again later", DK_STORY_SCREEN},
    {"project-manager-ignored", project_ignored, 0,
     "PROJECT: the digikit file of the project is ignored", DK_STORY_SCREEN},
    {"project-manager-no-data", project_no_data, 0, "PROJECT: a project with no digikit data",
     DK_STORY_SCREEN},
    {"project-manager-none", project_none, 0, "PROJECT: no current project", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_project_manager(unsigned *count)
{
    *count = (unsigned)(sizeof project_manager_stories / sizeof project_manager_stories[0]);
    return project_manager_stories;
}
