/* Scenario: the screens of the shortcut manager in the look of MIDI mappings, drawn with the shared components (detail list, key caps, hint strip, side panel). */
#include <dk/ui/components/detail_list.h>
#include <dk/ui/components/empty_page.h>
#include <dk/ui/ui.h>
#include "../stories.h"
#include "../../../modules/tool/digikit/midi-mappings/src/c/learn_icons.h"

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define KEYS(hold, sc_press) {DK_KEY_##hold, DK_KEY_##sc_press, 1}
#define NO_KEYS {0, 0, 0}

/* {name, value, keys, left, right, state, alert, header}; the first action of a pair keeps keys that two ask for: they do nothing for the second */
static const dk_detail_list_item sc_all[] = {
    {"NEXT TRACK", 0, KEYS(FUNC, UP), 0, 0, 0, 0, 0},
    {"PREV TRACK", 0, KEYS(FUNC, DOWN), 0, 0, "CHANGED", 0, 0},
    {"MUTE TRACK", 0, KEYS(TRK, NO), 0, 0, "DEVICE USES THESE KEYS", 0, 0},
    {"MANTRA PLAYER", 0, NO_KEYS, 0, 0, 0, 0, 1},
    {"NEXT MANTRA", 0, KEYS(TRK, PAGE), 0, 0, 0, 0, 0},
    {"PREV MANTRA", 0, KEYS(FUNC, PAGE), 0, 0, 0, 0, 0},
    {"RANDOM MANTRA", 0, KEYS(FUNC, PAGE), 0, 0, "KEYS TAKEN", 1, 0},
    {"SHOT", 0, NO_KEYS, 0, 0, 0, 0, 1},
    {"SLICE MODE", 0, KEYS(TRK, SRC), 0, 0, "MODULE PAGE ONLY", 0, 0},
    {"SLICE NUMBER", 0, NO_KEYS, 0, 0, "NOT ON THIS DEVICE", 0, 0},
    {"SLICE PREVIEW ON TRIG", 0, KEYS(TRK, YES), 0, 0, 0, 0, 0},
};

/* The owner of the rows says how many items it has and where the opened one is: headings are no items. */
static void sc_count_items(dk_detail_list_view *v)
{
    for (uint32_t i = 0; i < v->count; i++) {
        if (v->items[i].header)
            continue;
        v->item_position += i < v->cursor;
        v->item_count++;
    }
}

static dk_detail_list_view sc_list_view(const dk_detail_list_item *items, uint32_t count,
                                        uint32_t cursor, const char *group)
{
    dk_detail_list_view v = {0};
    v.items = items;
    v.count = count;
    v.cursor = cursor;
    v.group = group;
    v.device = dk_story_device();
    sc_count_items(&v);
    return v;
}

static void sc_show(const dk_canvas *c, uint32_t cursor, const char *group, const dk_glyph *icon)
{
    dk_detail_list_view v = sc_list_view(sc_all, COUNT(sc_all), cursor, group);
    v.icon = icon;
    dk_detail_list_draw(c, &v);
}

static void sc_list(const dk_canvas *c)
{
    sc_show(c, 0, "TRACK MANAGER", 0);
}
static void sc_changed(const dk_canvas *c)
{
    sc_show(c, 1, "TRACK MANAGER", 0);
}
static void sc_stock(const dk_canvas *c)
{
    sc_show(c, 2, "TRACK MANAGER", 0);
}
static void sc_taken(const dk_canvas *c)
{
    sc_show(c, 6, "MANTRA PLAYER", 0);
}
static void sc_page(const dk_canvas *c)
{
    sc_show(c, 8, "SHOT", 0);
}
static void sc_none(const dk_canvas *c)
{
    sc_show(c, 9, "SHOT", 0);
}
static void sc_note_project(const dk_canvas *c)
{
    sc_show(c, 0, "SAVE PROJECT TO KEEP", &learn_icon_warn);
}
static void sc_note_refused(const dk_canvas *c)
{
    sc_show(c, 0, "LIST FULL", &learn_icon_warn);
}
static void sc_empty(const dk_canvas *c)
{
    dk_empty_page_draw(c, 0, "NO ACTIONS", 0);
}

/* the filter: the side panel, and beside it the names of the group under its cursor */
static void sc_filter_draw(const dk_canvas *c, const char *const *groups, uint32_t count,
                           uint32_t chosen, const dk_detail_list_view *v,
                           const dk_scroll_text *scroll)
{
    const char *shown[8];
    dk_side_panel_style style = dk_side_panel_style_stock();
    dk_side_panel_view left = {DK_PANEL_SIDE_LEFT, 1, shown, count, 0, 0, chosen};
    dk_sub_canvas names = dk_canvas_sub(c, 74, 0, (int32_t)c->width - 74, (int32_t)c->height);
    for (uint32_t i = 0; i < count && i < COUNT(shown); i++)
        shown[i] = groups[i] + (i == chosen ? dk_scroll_text_offset(scroll, groups[i]) : 0);
    style.left_w = 69;
    dk_side_panel_draw(c, &left, &style);
    dk_detail_list_names_draw(&names.canvas, v);
}
static void sc_filter(const dk_canvas *c)
{
    static const char *const groups[] = {"ALL", "TRACK MANAGER", "MANTRA PLAYER", "SHOT"};
    const dk_detail_list_view v = sc_list_view(sc_all, 3, 0, "TRACK MANAGER");
    sc_filter_draw(c, groups, COUNT(groups), 1, &v, 0);
}
static void sc_long_panel(const dk_canvas *c)
{
    static const char *const groups[] = {"ALL", "TRACK MANAGER", "EUCLIDEAN SEQUENCER", "SHOT"};
    static const dk_detail_list_item items[] = {{"NEW PATTERN", 0, NO_KEYS, 0, 0, 0, 0, 0},
                                                {"ROTATE", 0, NO_KEYS, 0, 0, 0, 0, 0}};
    dk_detail_list_view v = sc_list_view(items, COUNT(items), COUNT(items), groups[2]);
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_scroll_text_follow(&scroll, groups[2]);
    scroll.offset = 6;
    v.scroll = &scroll;
    sc_filter_draw(c, groups, COUNT(groups), 2, &v, &scroll);
}
static void sc_only(const dk_canvas *c)
{
    dk_detail_list_view v = sc_list_view(sc_all, 3, 0, "TRACK MANAGER");
    v.narrowed = 1;
    dk_detail_list_draw(c, &v);
}
static void sc_long_name(const dk_canvas *c)
{
    dk_detail_list_view v = sc_list_view(sc_all, COUNT(sc_all), 10, "SHOT");
    dk_scroll_text scroll = dk_scroll_text_make();
    dk_scroll_text_follow(&scroll, sc_all[10].name);
    scroll.offset = 6;
    v.scroll = &scroll;
    dk_detail_list_draw(c, &v);
}
static void sc_menu(const dk_canvas *c)
{
    static const char *const items[] = {"CHANGE KEYS", "RESET"};
    const dk_side_panel_view right = {DK_PANEL_SIDE_RIGHT, 1, items, 2, 0, 0, 0};
    sc_changed(c);
    dk_side_panel_draw(c, &right, 0);
}

/* A hint of the keys at `x` in the last rows, in a box as wide as its text and without the dotted line. */
static void sc_key_hint(const dk_canvas *c, int32_t x, const char *text)
{
    dk_hint_strip_style style = dk_hint_strip_style_stock();
    dk_sub_canvas box = dk_canvas_sub(c, x, 53, c->text_width(c, text), style.height);
    style.rule_step = 0;
    dk_hint_strip_draw(&box.canvas, text, &style);
}

/* The page of the new keys of one action: the heading with the step squares, the action, the keys, and what YES and NO do. `yes` 0: no new keys yet. */
static void sc_keys_page(const dk_canvas *c, const char *words, const dk_glyph *icon,
                         const char *action, dk_key_combo keys, const char *yes)
{
    const uint32_t device = dk_story_device();
    const int32_t width = (int32_t)c->width;
    dk_sub_canvas squares = dk_title_bar_plain_draw(c, icon, words, dk_page_dots_steps_width(3), 0);
    dk_page_dots_steps_draw(&squares.canvas, 0, 3, 0);
    c->text_in(c, width / 2 - c->text_width_in(c, DK_FONT_LARGE, action) / 2, 6, DK_FONT_LARGE,
               action);
    if (yes) {
        const int32_t w = dk_key_caps_width(c, &keys, device, DK_KEY_CAPS_LARGE);
        dk_sub_canvas caps = dk_canvas_sub(c, width / 2 - w / 2, 24, w, DK_KEY_CAPS_LARGE_H);
        dk_key_caps_draw(&caps.canvas, &keys, device, DK_KEY_CAPS_LARGE);
        sc_key_hint(c, 4, yes);
        sc_key_hint(c, 124 - c->text_width(c, "NO: CANCEL"), "NO: CANCEL");
    } else {
        const int32_t w =
            c->text_width(c, "NOW") + 5 + dk_key_caps_width(c, &keys, device, DK_KEY_CAPS_SMALL);
        const int32_t x = width / 2 - w / 2;
        dk_sub_canvas caps;
        c->text(c, x, 32, "NOW");
        caps = dk_canvas_sub(c, x + c->text_width(c, "NOW") + 5, 31, width, DK_KEY_CAPS_SMALL_H);
        dk_key_caps_draw(&caps.canvas, &keys, device, DK_KEY_CAPS_SMALL);
        sc_key_hint(c, width / 2 - c->text_width(c, "NO: CANCEL") / 2, "NO: CANCEL");
    }
}
static void sc_press(const dk_canvas *c)
{
    sc_keys_page(c, "PRESS THE NEW KEYS", 0, "NEXT TRACK",
                 (dk_key_combo){DK_KEY_FUNC, DK_KEY_UP, 1}, 0);
}
static void sc_replaces(const dk_canvas *c)
{
    sc_keys_page(c, "REPLACES PATTERN SAVE", &learn_icon_warn, "NEXT TRACK",
                 (dk_key_combo){DK_KEY_FUNC, DK_KEY_YES, 1}, "YES: USE");
}
static void sc_state_replaces(const dk_canvas *c)
{
    sc_keys_page(c, "REPLACES PREV MANTRA", 0, "NEXT MANTRA",
                 (dk_key_combo){DK_KEY_FUNC, DK_KEY_PAGE, 1}, "YES: USE");
}
static void sc_save_for(const dk_canvas *c)
{
    static const dk_detail_list_item scopes[] = {{"EVERY PROJECT", 0, NO_KEYS, 0, 0, 0, 0, 0},
                                                 {"THIS PROJECT", 0, NO_KEYS, 0, 0, 0, 0, 0}};
    dk_detail_list_view v = sc_list_view(scopes, COUNT(scopes), 0, "SAVE FUNC+YES FOR");
    v.steps = (dk_paging){1, 3};
    dk_detail_list_draw(c, &v);
}

/* one action of one module, for the other states of the page */
static void sc_one(const dk_canvas *c, const char *module, dk_detail_list_item item,
                   const char *note)
{
    const dk_detail_list_view v = sc_list_view(&item, 1, 0, note ? note : module);
    dk_detail_list_draw(c, &v);
}
static void sc_group_keys(const dk_canvas *c)
{
    const dk_detail_list_item item = {
        "SELECT SLICE", 0, {DK_KEY_TRK, DK_KEY_TRIG1, 16}, 0, 0, 0, 0, 0};
    sc_one(c, "SHOT", item, 0);
}
static void sc_no_group(const dk_canvas *c)
{
    const dk_detail_list_item item = {"SELECT SLICE", 0, NO_KEYS, 0, 0, "NOT ON THIS DEVICE", 0, 0};
    sc_one(c, "SHOT", item, 0);
}
static void sc_no_keys(const dk_canvas *c)
{
    const dk_detail_list_item item = {"RANDOM SLICE", "NO KEYS", NO_KEYS, 0, 0, 0, 0, 0};
    sc_one(c, "SHOT", item, 0);
}
static void sc_state_page(const dk_canvas *c)
{
    const dk_detail_list_item item = {
        "SLICE MODE", 0, KEYS(TRK, PAGE), 0, 0, "MODULE PAGE ONLY", 0, 0};
    sc_one(c, "SHOT", item, 0);
}
static void sc_label_src(const dk_canvas *c)
{
    const dk_detail_list_item item = {"SLICE MODE", 0, KEYS(TRK, SRC), 0, 0, 0, 0, 0};
    sc_one(c, "SHOT", item, 0);
}
static void sc_label_mod(const dk_canvas *c)
{
    const dk_detail_list_item item = {"SLICE MODE", 0, KEYS(TRK, MOD), 0, 0, 0, 0, 0};
    sc_one(c, "SHOT", item, 0);
}
static void sc_with_note(const dk_canvas *c, const char *note)
{
    const dk_detail_list_item item = {"NEXT TRACK", 0, KEYS(FUNC, UP), 0, 0, 0, 0, 0};
    sc_one(c, "TRACK MANAGER", item, note);
}
static void sc_save_project(const dk_canvas *c)
{
    sc_with_note(c, "SAVE PROJECT TO KEEP");
}
static void sc_old_keys(const dk_canvas *c)
{
    sc_with_note(c, "THIS PROJECT: OLD KEYS");
}
static void sc_wrong_keys(const dk_canvas *c)
{
    sc_with_note(c, "NOT SAVED: WRONG KEYS");
}
static void sc_no_project(const dk_canvas *c)
{
    sc_with_note(c, "NOT SAVED: NO PROJECT");
}
static void sc_no_room(const dk_canvas *c)
{
    sc_with_note(c, "NOT SAVED: NO ROOM");
}
static void sc_update(const dk_canvas *c)
{
    sc_with_note(c, "UPDATE DIGIKIT");
}

static const dk_story shortcuts_stories[] = {
    {"shortcuts-state-page", sc_state_page, 0, "works on the module's page only", DK_STORY_SCREEN},
    {"shortcuts-state-no-group", sc_no_group, 0, "a key group that this device does not have",
     DK_STORY_SCREEN},
    {"shortcuts-state-group", sc_group_keys, 0, "a key group in one cap", DK_STORY_SCREEN},
    {"shortcuts-state-no-keys", sc_no_keys, 0, "an action with no keys", DK_STORY_SCREEN},
    {"shortcuts-state-label-src", sc_label_src, 0, "DN2 and Syntakt: the SRC key is printed SYN",
     DK_STORY_SCREEN},
    {"shortcuts-state-label-mod", sc_label_mod, 0, "Syntakt: the MOD key is printed LFO",
     DK_STORY_SCREEN},
    {"shortcuts-state-save-project", sc_save_project, 0, "the change is in the project",
     DK_STORY_SCREEN},
    {"shortcuts-state-old-keys", sc_old_keys, 0, "saved for every project; this one keeps its keys",
     DK_STORY_SCREEN},
    {"shortcuts-state-wrong-keys", sc_wrong_keys, 0, "not keys of this action", DK_STORY_SCREEN},
    {"shortcuts-state-no-project", sc_no_project, 0, "no project is open", DK_STORY_SCREEN},
    {"shortcuts-state-no-room", sc_no_room, 0, "the settings are full", DK_STORY_SCREEN},
    {"shortcuts-state-update", sc_update, 0, "DIGIKIT on the device is too old", DK_STORY_SCREEN},
    {"shortcuts-state-replaces-action", sc_state_replaces, 0, "another action has the new keys",
     DK_STORY_SCREEN},
    {"shortcuts-state-long-panel", sc_long_panel, 0, "a long name scrolls in the panel",
     DK_STORY_SCREEN},
    {"shortcuts-list", sc_list, 0,
     "the actions of the loaded modules, by module; the keys as key caps", DK_STORY_SCREEN},
    {"shortcuts-list-changed", sc_changed, 0, "keys that the user set", DK_STORY_SCREEN},
    {"shortcuts-list-device", sc_stock, 0, "the device uses these keys too", DK_STORY_SCREEN},
    {"shortcuts-list-taken", sc_taken, 0, "another action has these keys, so they do nothing here",
     DK_STORY_SCREEN},
    {"shortcuts-list-long", sc_long_name, 0, "a long name scrolls in its row", DK_STORY_SCREEN},
    {"shortcuts-list-filter", sc_filter, 0, "LEFT: the filter, by module", DK_STORY_SCREEN},
    {"shortcuts-list-only", sc_only, 0, "narrowed to one module", DK_STORY_SCREEN},
    {"shortcuts-list-page", sc_page, 0, "an action that works on one page", DK_STORY_SCREEN},
    {"shortcuts-list-none", sc_none, 0, "this device cannot have keys for the action",
     DK_STORY_SCREEN},
    {"shortcuts-menu", sc_menu, 0, "RIGHT: the menu; RESET only for changed keys", DK_STORY_SCREEN},
    {"shortcuts-press", sc_press, 0, "YES: hold a key and press another", DK_STORY_SCREEN},
    {"shortcuts-press-replaces", sc_replaces, 0, "the device uses the new keys: YES takes them",
     DK_STORY_SCREEN},
    {"shortcuts-press-save-for", sc_save_for, 0, "then where to save, when a project is open",
     DK_STORY_SCREEN},
    {"shortcuts-note-project", sc_note_project, 0,
     "the change is in the project: save it to keep it", DK_STORY_SCREEN},
    {"shortcuts-note-refused", sc_note_refused, 0, "why a change was not saved, until the next key",
     DK_STORY_SCREEN},
    {"shortcuts-empty", sc_empty, 0, "no loaded module has an action", DK_STORY_SCREEN},
};

const dk_story *dk_stories_scenarios_detail_list_shortcuts(unsigned *count)
{
    *count = (unsigned)(sizeof shortcuts_stories / sizeof shortcuts_stories[0]);
    return shortcuts_stories;
}
