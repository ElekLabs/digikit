/* opened_snapshot: see opened_snapshot.h. UP, DOWN, FUNC with them and the level knob move as in the other lists; LEFT narrows to one track, RIGHT opens the menu,
   NO goes back. */
#include "opened_snapshot.h"

#include <dk/core/text.h>
#include <dk/shared/keys.h>

static void heading_row(void *arg, uint32_t index, dk_browser_item *out)
{
    const opened_snapshot *opened = arg;
    out->header = knob_rows_knob(&opened->rows, index) < 0;
}

dk_browser_view opened_snapshot_browser(opened_snapshot *opened)
{
    dk_browser_view view = dk_browser_view_make(0, opened->rows.count);
    view.arg = opened;
    view.item = heading_row;
    return view;
}

uint32_t opened_snapshot_row(opened_snapshot *opened)
{
    const dk_browser_view rows = opened_snapshot_browser(opened);
    return dk_focus_list_selected(&opened->focus, opened->list, &rows);
}

static void select_row(opened_snapshot *opened, uint32_t row)
{
    const dk_browser_view rows = opened_snapshot_browser(opened);
    dk_focus_list_select(&opened->focus, opened->list, &rows, row);
}

/* The knob under the cursor, or 0. */
static const knob *under_cursor(opened_snapshot *opened)
{
    const int at = knob_rows_knob(&opened->rows, opened_snapshot_row(opened));
    return at < 0 ? 0 : &opened->knobs.knobs[at];
}

static void read_knobs(opened_snapshot *opened, const snapshots_calls *calls)
{
    saved_place_see(calls, opened->slot, &opened->seen);
    opened->broken = snapshot_store_load(calls, opened->slot, &opened->knobs);
    if (opened->only && !(knob_rows_tracks(&opened->knobs) & (1u << (opened->only - 1u))))
        opened->only = 0;
    knob_rows_of(&opened->rows, &opened->knobs, opened->only);
}

void opened_snapshot_load(opened_snapshot *opened, const snapshots_calls *calls)
{
    if (!opened->slot)
        return;
    const uint32_t row = opened_snapshot_row(opened);
    const knob *now = under_cursor(opened);
    const knob seen = now ? *now : (knob){{0, 0}, 0, 0, 0};
    read_knobs(opened, calls);
    const int there =
        now ? knob_rows_row(&opened->rows, knob_list_find(&opened->knobs, seen.id, seen.track))
            : -1;
    select_row(opened, there >= 0 ? (uint32_t)there : row);
    /* a list that changed outside is another one to choose from */
    opened->menu.open = 0;
    opened->filter.open = 0;
}

void opened_snapshot_open(opened_snapshot *opened, const snapshots_calls *calls, dk_ui_view *view,
                          uint8_t slot)
{
    opened->slot = slot;
    opened->only = 0;
    opened->yes = (yes_key){0, 0};
    opened->said[0] = 0;
    panel_menu_clear(&opened->menu);
    panel_menu_clear(&opened->filter);
    read_knobs(opened, calls);
    dk_focus_init(&opened->focus, view);
    opened->list = dk_focus_add_list(&opened->focus);
    select_row(opened, 0);
}

void opened_snapshot_close(opened_snapshot *opened)
{
    opened->slot = 0;
}

void opened_snapshot_say(opened_snapshot *opened, const char *words)
{
    dk_text_copy(opened->said, sizeof opened->said, words ? words : "");
}

void opened_snapshot_chord(opened_snapshot *opened)
{
    yes_key_used(&opened->yes);
    opened->menu.open = 0;
    opened->filter.open = 0;
}

static void open_menu(opened_snapshot *opened)
{
    const knob *k = under_cursor(opened);
    if (!k)
        return;
    opened->target = *k;
    panel_menu_clear(&opened->menu);
    panel_menu_add(&opened->menu, OPENED_MENU_REMOVE);
    panel_menu_open(&opened->menu, OPENED_MENU_REMOVE);
}

/* ALL and the tracks that have a knob; one track has nothing to narrow. */
static void open_filter(opened_snapshot *opened)
{
    const uint32_t tracks = knob_rows_tracks(&opened->knobs);
    panel_menu_clear(&opened->filter);
    if (!(tracks & (tracks - 1u)))
        return;
    panel_menu_add(&opened->filter, 0);
    for (uint32_t track = 0; track < KNOB_ROWS_TRACKS; track++)
        if (tracks & (1u << track))
            panel_menu_add(&opened->filter, (uint8_t)(track + 1u));
    panel_menu_open(&opened->filter, opened->only);
}

static void keep_track(opened_snapshot *opened, uint32_t only)
{
    if (only == opened->only)
        return;
    opened->only = (uint8_t)only;
    knob_rows_of(&opened->rows, &opened->knobs, only);
    select_row(opened, 0);
}

uint32_t opened_snapshot_shown_track(const opened_snapshot *opened)
{
    return opened->filter.open ? opened->filter.item[opened->filter.row] : opened->only;
}

/* A panel takes every key. RIGHT picks a track at once, as YES does at its release. */
static opened_answer panel_key(opened_snapshot *opened, const dk_input_event *e)
{
    if (e->kind != DK_INPUT_KEY)
        return OPENED_TAKEN;
    const int down = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    if (opened->menu.open)
        return panel_menu_key(&opened->menu, e->control, down) == OPENED_MENU_REMOVE ? OPENED_REMOVE
                                                                                     : OPENED_TAKEN;
    const int picked = down && e->control == DK_KEY_RIGHT
                           ? panel_menu_pick(&opened->filter)
                           : panel_menu_key(&opened->filter, e->control, down);
    if (picked >= 0)
        keep_track(opened, (uint32_t)picked);
    return OPENED_TAKEN;
}

/* An empty place: YES and RIGHT start EDIT, YES at its release as on the page. */
static opened_answer empty_key(opened_snapshot *opened, const dk_input_event *e)
{
    if (e->kind != DK_INPUT_KEY)
        return OPENED_TAKEN;
    const int down = (e->flags & DK_INPUT_FLAG_DOWN) != 0;
    if (e->control == DK_KEY_YES) {
        if (!down)
            return yes_key_release(&opened->yes) && !opened->broken ? OPENED_EDIT : OPENED_TAKEN;
        if (!opened->yes.down)
            yes_key_press(&opened->yes);
        return OPENED_TAKEN;
    }
    if (down && e->control == DK_KEY_NO)
        return OPENED_BACK;
    if (down && e->control == DK_KEY_RIGHT && !opened->broken)
        return OPENED_EDIT;
    return OPENED_PASS;
}

opened_answer opened_snapshot_key(opened_snapshot *opened, const dk_input_event *e)
{
    if (e->kind != DK_INPUT_KEY && e->kind != DK_INPUT_ENCODER)
        return OPENED_PASS;
    const int key = e->kind == DK_INPUT_KEY;
    const int down = key && (e->flags & DK_INPUT_FLAG_DOWN);
    /* the words stay until the next key or turn, not until the release of the key that asked */
    if (!key || down)
        opened->said[0] = 0;
    if (opened->menu.open || opened->filter.open)
        return panel_key(opened, e);
    if (!opened->rows.count)
        return empty_key(opened, e);
    const int func = key && (e->flags & DK_INPUT_FLAG_FUNC);
    if (down && !func && e->control == DK_KEY_RIGHT) {
        open_menu(opened);
        return OPENED_TAKEN;
    }
    if (down && !func && e->control == DK_KEY_LEFT) {
        open_filter(opened);
        return OPENED_TAKEN;
    }
    if (down && e->control == DK_KEY_NO)
        return OPENED_BACK;
    const dk_browser_view rows = opened_snapshot_browser(opened);
    const dk_focus_sources sources = dk_focus_sources_make(0, &rows);
    dk_route route;
    dk_focus_route(&opened->focus, e, &sources, &route);
    return route.handled ? OPENED_TAKEN : OPENED_PASS;
}
