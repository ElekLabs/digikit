/* PROTOTYPE (lane/snapshots-look, never merged): the screens of SNAPSHOTS with made-up data. One function per state. Design: docs/design/snapshots.md. */
#include "../stories.h"
#include "snapshots-look/sn_screens.h"

/* snapshots 1, 2, 3, 5, 9 and 12 hold knobs; 3 is on; A is 1 and B is 2 */
#define SN_USED (1u | 2u | 4u | 16u | 256u | 2048u)

#define SN_GRID(fn, ...)                                                                           \
    static void fn(const dk_canvas *c)                                                             \
    {                                                                                              \
        static const sn_grid g = {__VA_ARGS__};                                                    \
        sn_grid_draw(c, &g);                                                                       \
    }
SN_GRID(sn_page, SN_USED, 3, 1, 2, 3, "3: 6 KNOBS, ON")
SN_GRID(sn_page_empty_slot, SN_USED, 3, 1, 2, 4, "4: EMPTY")
SN_GRID(sn_page_none, 0, 0, 0, 0, 1, "NO SNAPSHOTS")
SN_GRID(sn_refuse_project, 0, 0, 0, 0, 1, "SAVE PROJECT FIRST")
SN_GRID(sn_page_other_pattern, SN_USED, 0, 1, 2, 3, "3: ON IN PATTERN A01")

static void sn_look_b(const dk_canvas *c)
{
    sn_list_draw(c, 2);
}
static void sn_look_b_empty(const dk_canvas *c)
{
    sn_list_draw(c, 3);
}
static void sn_empty_page(const dk_canvas *c)
{
    dk_empty_page_draw(c, 0, "EMPTY", "EDIT");
}

static void sn_open(const dk_canvas *c)
{
    sn_knobs_draw(c, sn_knobs, SN_COUNT(sn_knobs), 1, "3: TRACK 1");
}
static void sn_open_next(const dk_canvas *c)
{
    sn_knobs_draw(c, sn_knobs, SN_COUNT(sn_knobs), 7, "3: TRACK 5");
}
static void sn_open_filter(const dk_canvas *c)
{
    static const char *const items[] = {"ALL", "TRACK 1", "TRACK 2", "TRACK 5"};
    sn_knobs_draw(c, sn_knobs, SN_COUNT(sn_knobs), 1, "3: TRACK 1");
    sn_panel(c, DK_PANEL_SIDE_LEFT, items, 4, 1);
}
static void sn_open_menu(const dk_canvas *c)
{
    static const char *const items[] = {"REMOVE"};
    sn_knobs_draw(c, sn_knobs, SN_COUNT(sn_knobs), 1, "3: TRACK 1");
    sn_panel(c, DK_PANEL_SIDE_RIGHT, items, 1, 0);
}

static const char *const sn_menu_items[] = {"EDIT", "SET A", "SET B", "MORPH", "COPY", "CLEAR"};
static void sn_menu(const dk_canvas *c)
{
    sn_page(c);
    sn_panel(c, DK_PANEL_SIDE_RIGHT, sn_menu_items, SN_COUNT(sn_menu_items), 0);
}
static void sn_menu_empty(const dk_canvas *c)
{
    static const char *const items[] = {"EDIT", "PASTE", "MORPH"};
    sn_page_empty_slot(c);
    sn_panel(c, DK_PANEL_SIDE_RIGHT, items, 3, 0);
}

static void sn_edit_start(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_move, "EDIT 3: TURN KNOBS", 0);
}
static void sn_edit_turned(const dk_canvas *c)
{
    sn_over_page(c, 4, 0, "EDIT 3: 3 KNOBS", "YES: SAVE");
}
static void sn_edit_idle(const dk_canvas *c)
{
    sn_over_page(c, -1, 0, "YES: SAVE", "NO: CANCEL");
}
static void sn_edit_saved(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_tick, "SNAPSHOT 3 SAVED", 0);
}
static void sn_note_on(const dk_canvas *c)
{
    sn_over_page(c, -1, 0, "SNAPSHOT 3 ON", 0);
}
static void sn_note_off(const dk_canvas *c)
{
    sn_over_page(c, -1, 0, "SNAPSHOT 3 OFF", 0);
}

static void sn_morph_off(const dk_canvas *c)
{
    sn_morph_draw(c, -1, "OFF", "TURN ANY KNOB", 1);
}
static void sn_morph_a(const dk_canvas *c)
{
    sn_morph_draw(c, 0, "A", "YES: OFF", 1);
}
static void sn_morph_mid(const dk_canvas *c)
{
    sn_morph_draw(c, 64, "64", "YES: OFF", 1);
}
static void sn_morph_b(const dk_canvas *c)
{
    sn_morph_draw(c, 127, "B", "YES: OFF", 1);
}

static void sn_refuse_room(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_warn, "NOT SAVED: NO ROOM", 0);
}
static void sn_refuse_knobs(const dk_canvas *c)
{
    sn_over_page(c, 4, &dk_screen_icon_warn, "EDIT 3: MAX 48 KNOBS", 0);
}
static void sn_refuse_record(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_warn, "STOP RECORDING FIRST", 0);
}
static void sn_refuse_pattern(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_warn, "EDIT 3: GO TO A01", 0);
}
static void sn_refuse_fx(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_warn, "NO FX KNOBS", 0);
}
static void sn_refuse_analog(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_warn, "ONLY TRACKS 1-8", 0);
}
static void sn_refuse_note_gone(const dk_canvas *c)
{
    sn_over_page(c, -1, &dk_screen_icon_warn, "1 KNOB NOT LOADED", 0);
}
static void sn_refuse_gone(const dk_canvas *c)
{
    sn_knobs_draw(c, sn_knobs_gone, SN_COUNT(sn_knobs_gone), 1, "3: TRACK 5");
}
static void sn_refuse_ab(const dk_canvas *c)
{
    sn_morph_draw(c, -1, "SET A AND B", "NO: BACK", 0);
}

#define SN_STORY(name, fn, desc) {name, fn, 0, desc, DK_STORY_SCREEN}
static const dk_story sn_stories[] = {
    SN_STORY("snapshots-a-page", sn_page, "LOOK A: 3 is on; A and B; dotted is empty"),
    SN_STORY("snapshots-a-empty-slot", sn_page_empty_slot, "LOOK A: the cursor on an empty one"),
    SN_STORY("snapshots-a-other-pattern", sn_page_other_pattern,
             "on in another pattern than this one"),
    SN_STORY("snapshots-b-page", sn_look_b, "LOOK B: a list, with the keys of each"),
    SN_STORY("snapshots-b-empty-slot", sn_look_b_empty, "LOOK B: an empty one"),
    SN_STORY("snapshots-empty-none", sn_page_none, "look A with no snapshot yet"),
    SN_STORY("snapshots-empty-open", sn_empty_page, "YES on an empty one; RIGHT: EDIT"),
    SN_STORY("snapshots-open", sn_open, "YES: its knobs, by track"),
    SN_STORY("snapshots-open-next", sn_open_next, "a knob of a module"),
    SN_STORY("snapshots-open-filter", sn_open_filter, "LEFT: one track"),
    SN_STORY("snapshots-open-menu", sn_open_menu, "RIGHT: take the knob out"),
    SN_STORY("snapshots-menu", sn_menu, "RIGHT on the page"),
    SN_STORY("snapshots-menu-empty", sn_menu_empty, "on an empty one, after COPY"),
    SN_STORY("snapshots-edit-1-start", sn_edit_start, "1: after EDIT, over the page you were on"),
    SN_STORY("snapshots-edit-2-turned", sn_edit_turned, "2: three knobs turned"),
    SN_STORY("snapshots-edit-3-idle", sn_edit_idle, "3: after a moment without input"),
    SN_STORY("snapshots-edit-4-saved", sn_edit_saved, "4: saved; the knobs are back"),
    SN_STORY("snapshots-note-on", sn_note_on, "YES + TRIG 3, for one second"),
    SN_STORY("snapshots-note-off", sn_note_off, "the same again: back"),
    SN_STORY("snapshots-morph-0-off", sn_morph_off, "MORPH before the first turn"),
    SN_STORY("snapshots-morph-1-a", sn_morph_a, "at 0: all of A"),
    SN_STORY("snapshots-morph-2-mid", sn_morph_mid, "in the middle"),
    SN_STORY("snapshots-morph-3-b", sn_morph_b, "at 127: all of B"),
    SN_STORY("snapshots-refuse-project", sn_refuse_project, "project never saved"),
    SN_STORY("snapshots-refuse-room", sn_refuse_room, "YES at the end of EDIT; EDIT stays"),
    SN_STORY("snapshots-refuse-knobs", sn_refuse_knobs, "the 49th knob"),
    SN_STORY("snapshots-refuse-record", sn_refuse_record, "EDIT during live recording"),
    SN_STORY("snapshots-refuse-pattern", sn_refuse_pattern, "pattern changed during EDIT"),
    SN_STORY("snapshots-refuse-fx", sn_refuse_fx, "an FX page during EDIT (first steps)"),
    SN_STORY("snapshots-refuse-analog", sn_refuse_analog, "Syntakt: an analog track during EDIT"),
    SN_STORY("snapshots-refuse-gone", sn_refuse_gone, "opened: the module is not loaded"),
    SN_STORY("snapshots-refuse-note-gone", sn_refuse_note_gone, "key press: the rest is set"),
    SN_STORY("snapshots-refuse-ab", sn_refuse_ab, "MORPH without A and B"),
};

const dk_story *dk_stories_scenarios_snapshots(unsigned *count)
{
    *count = (unsigned)(sizeof sn_stories / sizeof sn_stories[0]);
    return sn_stories;
}
