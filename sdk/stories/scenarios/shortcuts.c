/* PROTOTYPE (lane/mappings-look, never merged): the shortcut manager in the look of MIDI mappings. It keeps what modules/tool/digikit/shortcut-manager does:
   the actions of all loaded modules, their marks, new keys by pressing them, the question for keys the device uses, every project or this one, reset, and the
   reason a change is not saved. */
#include <dk/ui/ui.h>
#include "../stories.h"
#include "mappings-look/open_list.h"
#include "mappings-look/shortcut_screens.h"

static const open_list_row sc_track[] = {
    {"NEXT TRACK", 0, "FUNC", "UP", 0, 0, 0},
    {"PREV TRACK", 0, "FUNC", "DN", 0, "CHANGED", 0},
    {"MUTE TRACK", 0, "TRK", "NO", 0, "DEVICE USES THESE KEYS", 0},
};
static const open_list_row sc_mantra[] = {
    {"NEXT MANTRA", 0, "TRK", "PAGE", 0, 0, 0},
    {"PREV MANTRA", 0, "FUNC", "PAGE", 0, "KEYS CLASH", 1},
    {"RANDOM MANTRA", 0, "FUNC", "PAGE", 0, "KEYS CLASH", 1},
};
static const open_list_row sc_shot[] = {
    {"SLICE MODE", 0, "TRK", "SRC", 0, "ONE PAGE ONLY", 0},
    {"SLICE NUMBER", 0, 0, 0, 0, "NOT ON THIS DEVICE", 0},
};
static const open_list_group sc_groups[3] = {
    {"TRACK MANAGER", sc_track, 3}, {"MANTRA PLAYER", sc_mantra, 3}, {"SHOT", sc_shot, 2}};

static void sc_list(const dk_canvas *c, int group, int at, const char *note, const uint16_t *icon)
{
    const open_list v = {sc_groups, 3, group, at, note, icon, 0, 0};
    open_list_draw(c, &v);
}

#define SC_STORY(fn, call)                                                                         \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        call;                                                                                      \
    }
SC_STORY(sc_s_list, sc_list(c, 0, 0, 0, 0))
SC_STORY(sc_s_changed, sc_list(c, 0, 1, 0, 0))
SC_STORY(sc_s_stock, sc_list(c, 0, 2, 0, 0))
SC_STORY(sc_s_clash, sc_list(c, 1, 1, 0, 0))
SC_STORY(sc_s_page, sc_list(c, 2, 0, 0, 0))
SC_STORY(sc_s_none, sc_list(c, 2, 1, 0, 0))
SC_STORY(sc_s_project, sc_list(c, 0, 0, "SAVE THE PROJECT", mk_warn))
SC_STORY(sc_s_refused, sc_list(c, 0, 0, "NOT SAVED: NO ROOM", mk_warn))
SC_STORY(sc_s_empty, empty_text(c, "NO ACTIONS"))

static void sc_s_menu(const dk_canvas *c)
{
    static const char *const items[] = {"CHANGE KEYS", "RESET"};
    dk_side_panel_view right = {DK_PANEL_SIDE_RIGHT, 1, items, 2, 0, 0, 0};
    sc_list(c, 0, 1, 0, 0);
    dk_side_panel_draw(c, &right, 0);
}

static void sc_s_press(const dk_canvas *c)
{
    const keys_page p = {"PRESS THE NEW KEYS", 0, "NEXT TRACK", "FUNC", "UP", 0};
    keys_page_draw(c, &p);
}

static void sc_s_replaces(const dk_canvas *c)
{
    const keys_page p = {"REPLACES PATTERN SAVE", mk_warn, "NEXT TRACK", "FUNC", "YES", "YES: USE"};
    keys_page_draw(c, &p);
}

static void sc_s_save_for(const dk_canvas *c)
{
    static const open_list_row scopes[] = {{"EVERY PROJECT", 0, 0, 0, 0, 0, 0},
                                           {"THIS PROJECT", 0, 0, 0, 0, 0, 0}};
    static const open_list_group group[1] = {{"SAVE FUNC+YES FOR", scopes, 2}};
    const open_list v = {group, 1, 0, 0, 0, 0, 2, 0};
    open_list_draw(c, &v);
}

static const dk_story sc_stories[] = {
    {"shortcuts-list", sc_s_list, 0,
     "the actions of the loaded modules, by module; the keys as key caps", DK_STORY_SCREEN},
    {"shortcuts-list-changed", sc_s_changed, 0, "keys that the user set", DK_STORY_SCREEN},
    {"shortcuts-list-device", sc_s_stock, 0, "the device uses these keys too", DK_STORY_SCREEN},
    {"shortcuts-list-clash", sc_s_clash, 0, "two actions with the same keys", DK_STORY_SCREEN},
    {"shortcuts-list-page", sc_s_page, 0, "an action that works on one page", DK_STORY_SCREEN},
    {"shortcuts-list-none", sc_s_none, 0, "this device cannot have keys for the action",
     DK_STORY_SCREEN},
    {"shortcuts-menu", sc_s_menu, 0, "RIGHT: the menu; RESET only for changed keys",
     DK_STORY_SCREEN},
    {"shortcuts-press", sc_s_press, 0, "YES: hold a key and press another", DK_STORY_SCREEN},
    {"shortcuts-press-replaces", sc_s_replaces, 0, "the device uses the new keys: YES takes them",
     DK_STORY_SCREEN},
    {"shortcuts-press-save-for", sc_s_save_for, 0, "then where to save, when a project is open",
     DK_STORY_SCREEN},
    {"shortcuts-note-project", sc_s_project, 0, "the change is in the project: save it to keep it",
     DK_STORY_SCREEN},
    {"shortcuts-note-refused", sc_s_refused, 0, "why a change was not saved, until the next key",
     DK_STORY_SCREEN},
    {"shortcuts-empty", sc_s_empty, 0, "no loaded module has an action", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_shortcuts(unsigned *count)
{
    *count = (unsigned)(sizeof sc_stories / sizeof sc_stories[0]);
    return sc_stories;
}
