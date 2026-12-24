/* The screens of digikit/track-manager: the manager (SETTINGS > TRACK MANAGER) and the name hint ([TRK]+[YES]), drawn by the device's own draws (manager_screen.c,
   hint_screen.c) on views the stories fill. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../../modules/tool/digikit/track-manager/src/c/manager_fill.h"
#include "../../../modules/tool/digikit/track-manager/src/c/hint_screen.c"
#include "../../../modules/tool/digikit/track-manager/src/c/manager_screen.c"
#include "../../../modules/tool/digikit/track-manager/src/c/track_names.c"

static void manager(const dk_canvas *c, uint32_t tracks, uint32_t cursor)
{
    static const char *const text[16] = {"KICK", "SNARE",    "", "HAT CLOSED", "SUB BASS STAB 1",
                                         "",     "CHORDS",   "", "PERC LOOP",  "",
                                         "",     "VOX CHOP", "", "",           "FX RISER",
                                         "PAD"};
    track_names names;
    track_names_init(&names, tracks);
    for (uint32_t t = 0; t < tracks; t++)
        track_names_rename(&names, t, text[t]);
    manager_screen screen;
    char line[TRACK_TEXT_LINE_MAX];
    manager_fill(&screen, line, &names, cursor);
    manager_screen_draw(c, &screen);
}

static void manager_first(const dk_canvas *c)
{
    manager(c, 16, 0);
}
static void manager_unnamed(const dk_canvas *c)
{
    manager(c, 16, 2);
}
static void manager_long(const dk_canvas *c)
{
    manager(c, 16, 4);
}
static void manager_last(const dk_canvas *c)
{
    manager(c, 16, 15);
}
static void manager_twelve(const dk_canvas *c)
{
    manager(c, 12, 11);
}

/* the hint over a stand-in for a stock page (frames where its knobs are), so the rows it covers show */
static void hint(const dk_canvas *c, uint32_t track, const char *name)
{
    for (int32_t i = 0; i < 8; i++) {
        const int32_t x = 4 + (i % 4) * 31, y = 10 + (i / 4) * 28;
        c->frame_rect(c, x, y, x + 26, y + 24, 1);
    }
    char line[TRACK_TEXT_LINE_MAX];
    track_text_line(line, track, name);
    const hint_screen screen = {line};
    hint_screen_draw(c, &screen);
}

static void hint_named(const dk_canvas *c)
{
    hint(c, 0, "KICK");
}
static void hint_unnamed(const dk_canvas *c)
{
    hint(c, 2, "");
}
static void hint_long(const dk_canvas *c)
{
    hint(c, 4, "SUB BASS STAB 1");
}

static const dk_story track_manager_stories[] = {
    {"track-manager-first", manager_first, 0, "TRACK MANAGER: the first track, with a name",
     DK_STORY_SCREEN},
    {"track-manager-unnamed", manager_unnamed, 0, "TRACK MANAGER: a track with no name",
     DK_STORY_SCREEN},
    {"track-manager-long", manager_long, 0, "TRACK MANAGER: a name of 15 characters",
     DK_STORY_SCREEN},
    {"track-manager-last", manager_last, 0, "TRACK MANAGER: the last track", DK_STORY_SCREEN},
    {"track-manager-twelve", manager_twelve, 0, "TRACK MANAGER on a device with 12 tracks",
     DK_STORY_SCREEN},
    {"track-manager-hint-named", hint_named, 0, "the track name over a page", DK_STORY_SCREEN},
    {"track-manager-hint-unnamed", hint_unnamed, 0, "the hint of a track with no name",
     DK_STORY_SCREEN},
    {"track-manager-hint-long", hint_long, 0, "the hint with a name of 15 characters",
     DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_track_manager(unsigned *count)
{
    *count = (unsigned)(sizeof track_manager_stories / sizeof track_manager_stories[0]);
    return track_manager_stories;
}
