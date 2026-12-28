/* PROTOTYPE (lane/mappings-look, never merged): the shortcut manager in the look of MIDI mappings. It keeps what modules/tool/digikit/shortcut-manager does:
   the actions of all loaded modules, their marks, new keys by pressing them, the question for keys the device uses, every project or this one, reset, and the
   reason a change is not saved. */
#include <dk/shared/key_labels.h>
#include <dk/shared/keys.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "mappings-look/open_list.h"
#include "mappings-look/shortcut_screens.h"

static const open_list_row sc_track[] = {
    {"NEXT TRACK", 0, "FUNC", "UP", 0, 0, 0},
    {"PREV TRACK", 0, "FUNC", "DN", 0, "CHANGED", 0},
    {"MUTE TRACK", 0, "TRK", "NO", 0, "DEVICE USES THESE KEYS", 0},
};
/* the first action keeps keys that two ask for: they do nothing for the second */
static const open_list_row sc_mantra[] = {
    {"NEXT MANTRA", 0, "TRK", "PAGE", 0, 0, 0},
    {"PREV MANTRA", 0, "FUNC", "PAGE", 0, 0, 0},
    {"RANDOM MANTRA", 0, "FUNC", "PAGE", 0, "KEYS TAKEN", 1},
};
static const open_list_row sc_shot[] = {
    {"SLICE MODE", 0, "TRK", "SRC", 0, "MODULE PAGE ONLY", 0},
    {"SLICE NUMBER", 0, 0, 0, 0, "NOT ON THIS DEVICE", 0},
    {"SLICE PREVIEW ON TRIG", 0, "TRK", "YES", 0, 0, 0},
};
static const open_list_group sc_groups[3] = {
    {"TRACK MANAGER", sc_track, 3}, {"MANTRA PLAYER", sc_mantra, 3}, {"SHOT", sc_shot, 3}};

static void sc_list(const dk_canvas *c, int group, int at, const char *note, const uint16_t *icon)
{
    const open_list v = {sc_groups, 3, group, at, note, icon, 0, 0, 0, 0};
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
SC_STORY(sc_s_taken, sc_list(c, 1, 2, 0, 0))
SC_STORY(sc_s_page, sc_list(c, 2, 0, 0, 0))
SC_STORY(sc_s_none, sc_list(c, 2, 1, 0, 0))
SC_STORY(sc_s_project, sc_list(c, 0, 0, "SAVE PROJECT TO KEEP", mk_warn))
SC_STORY(sc_s_refused, sc_list(c, 0, 0, "LIST FULL", mk_warn))
SC_STORY(sc_s_empty, empty_text(c, "NO ACTIONS"))

static void sc_s_filter(const dk_canvas *c)
{
    static const char *const items[] = {"ALL", "TRACK MANAGER", "MANTRA PLAYER", "SHOT"};
    open_list_filter_draw(c, items, 4, 1, &sc_groups[0], 0, 0);
}
static void sc_s_only(const dk_canvas *c)
{
    const open_list v = {sc_groups, 1, 0, 0, 0, 0, 0, 0, 1, 0};
    open_list_draw(c, &v);
}
static void sc_s_long(const dk_canvas *c)
{
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_scroll_text_follow(&scroll, sc_shot[2].name);
    scroll.offset = 6;
    const open_list v = {sc_groups, 3, 2, 2, 0, 0, 0, 0, 0, &scroll};
    open_list_draw(c, &v);
}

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
    const open_list v = {group, 1, 0, 0, 0, 0, 2, 0, 0, 0};
    open_list_draw(c, &v);
}

/* ---- the other states of today's page ---- */
static void sc_one(const dk_canvas *c, const char *module, const open_list_row *row,
                   const char *note)
{
    const open_list_group group[1] = {{module, row, 1}};
    const open_list v = {group, 1, 0, 0, note, 0, 0, 0, 0, 0};
    open_list_draw(c, &v);
}

static void sc_t_group(const dk_canvas *c)
{
    static const open_list_row row = {"SELECT SLICE", 0, "TRK", "TRIG 1-16", 0, 0, 0};
    sc_one(c, "SHOT", &row, 0);
}
static void sc_t_no_group(const dk_canvas *c)
{
    static const open_list_row row = {"SELECT SLICE", 0, 0, 0, 0, "NOT ON THIS DEVICE", 0};
    sc_one(c, "SHOT", &row, 0);
}
static void sc_t_no_keys(const dk_canvas *c)
{
    static const open_list_row row = {"RANDOM SLICE", "NO KEYS", 0, 0, 0, 0, 0};
    sc_one(c, "SHOT", &row, 0);
}
static void sc_t_page(const dk_canvas *c)
{
    static const open_list_row row = {"SLICE MODE", 0, "TRK", "PAGE", 0, "MODULE PAGE ONLY", 0};
    sc_one(c, "SHOT", &row, 0);
}
/* the key caps take what the panel of the device prints */
static void sc_label(const dk_canvas *c, dk_key key, const char *name)
{
    const char *printed = dk_key_label(dk_story_device(), key);
    const open_list_row row = {"SLICE MODE", 0, "TRK", printed ? printed : name, 0, 0, 0};
    sc_one(c, "SHOT", &row, 0);
}
static void sc_t_label_src(const dk_canvas *c)
{
    sc_label(c, DK_KEY_SRC, "SRC");
}
static void sc_t_label_mod(const dk_canvas *c)
{
    sc_label(c, DK_KEY_MOD, "MOD");
}
static void sc_t_note(const dk_canvas *c, const char *note)
{
    static const open_list_row row = {"NEXT TRACK", 0, "FUNC", "UP", 0, 0, 0};
    sc_one(c, "TRACK MANAGER", &row, note);
}
SC_STORY(sc_t_save, sc_t_note(c, "SAVE PROJECT TO KEEP"))
SC_STORY(sc_t_old, sc_t_note(c, "THIS PROJECT: OLD KEYS"))
SC_STORY(sc_t_wrong, sc_t_note(c, "NOT SAVED: WRONG KEYS"))
SC_STORY(sc_t_project, sc_t_note(c, "NOT SAVED: NO PROJECT"))
SC_STORY(sc_t_room, sc_t_note(c, "NOT SAVED: NO ROOM"))
SC_STORY(sc_t_update, sc_t_note(c, "UPDATE DIGIKIT"))

static void sc_t_replaces(const dk_canvas *c)
{
    const keys_page p = {"REPLACES PREV MANTRA", 0, "NEXT MANTRA", "FUNC", "PAGE", "YES: USE"};
    keys_page_draw(c, &p);
}
static void sc_t_long_panel(const dk_canvas *c)
{
    static const char *const items[] = {"ALL", "TRACK MANAGER", "EUCLIDEAN SEQUENCER", "SHOT"};
    static const open_list_row rows[] = {{"NEW PATTERN", 0, 0, 0, 0, 0, 0},
                                         {"ROTATE", 0, 0, 0, 0, 0, 0}};
    static const open_list_group group = {"EUCLIDEAN SEQUENCER", rows, 2};
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_scroll_text_follow(&scroll, items[2]);
    scroll.offset = 6;
    open_list_filter_draw(c, items, 4, 2, &group, -1, &scroll);
}

static const dk_story sc_stories[] = {
    {"shortcuts-state-page", sc_t_page, 0, "works on the module's page only (P today)",
     DK_STORY_SCREEN},
    {"shortcuts-state-no-group", sc_t_no_group, 0, "a key group that this device does not have",
     DK_STORY_SCREEN},
    {"shortcuts-state-group", sc_t_group, 0, "a key group in one cap", DK_STORY_SCREEN},
    {"shortcuts-state-no-keys", sc_t_no_keys, 0, "an action with no keys", DK_STORY_SCREEN},
    {"shortcuts-state-label-src", sc_t_label_src, 0, "DN2 and Syntakt: the SRC key is printed SYN",
     DK_STORY_SCREEN},
    {"shortcuts-state-label-mod", sc_t_label_mod, 0, "Syntakt: the MOD key is printed LFO",
     DK_STORY_SCREEN},
    {"shortcuts-state-save-project", sc_t_save, 0, "the change is in the project", DK_STORY_SCREEN},
    {"shortcuts-state-old-keys", sc_t_old, 0, "saved for every project; this one keeps its keys",
     DK_STORY_SCREEN},
    {"shortcuts-state-wrong-keys", sc_t_wrong, 0, "not keys of this action", DK_STORY_SCREEN},
    {"shortcuts-state-no-project", sc_t_project, 0, "no project is open", DK_STORY_SCREEN},
    {"shortcuts-state-no-room", sc_t_room, 0, "the settings are full", DK_STORY_SCREEN},
    {"shortcuts-state-update", sc_t_update, 0, "DIGIKIT on the device is too old", DK_STORY_SCREEN},
    {"shortcuts-state-replaces-action", sc_t_replaces, 0, "another action has the new keys",
     DK_STORY_SCREEN},
    {"shortcuts-state-long-panel", sc_t_long_panel, 0, "a long name scrolls in the panel",
     DK_STORY_SCREEN},
    {"shortcuts-list", sc_s_list, 0,
     "the actions of the loaded modules, by module; the keys as key caps", DK_STORY_SCREEN},
    {"shortcuts-list-changed", sc_s_changed, 0, "keys that the user set", DK_STORY_SCREEN},
    {"shortcuts-list-device", sc_s_stock, 0, "the device uses these keys too", DK_STORY_SCREEN},
    {"shortcuts-list-taken", sc_s_taken, 0,
     "another action has these keys, so they do nothing here", DK_STORY_SCREEN},
    {"shortcuts-list-long", sc_s_long, 0, "a long name scrolls in its row", DK_STORY_SCREEN},
    {"shortcuts-list-filter", sc_s_filter, 0, "LEFT: the filter, by module", DK_STORY_SCREEN},
    {"shortcuts-list-only", sc_s_only, 0, "narrowed to one module", DK_STORY_SCREEN},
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
