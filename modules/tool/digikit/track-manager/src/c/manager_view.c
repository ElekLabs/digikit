/* manager_view: see manager_view.h. */
#include "manager_view.h"

#include <dk/platform/input_event.h>
#include <dk/platform/settings.h>

/* a chain of key tests would become a PC-relative jump table, which is not ColdFire code the packer accepts */
#pragma GCC optimize("no-jump-tables")

#include "active_track.h"
#include "grid_cursor.h"
#include "manager_fill.h"
#include "track_text.h"

#define TITLE_MAX 24

static dk_ui *ui;
static track_names *names;
static dk_settings *settings;
static dk_ui_view *view; /* the open page, or 0 */
static grid_cursor cursor;
static uint32_t editing; /* the track the naming screen is open for */

static void save(void)
{
    uint8_t value[TRACK_NAMES_ENCODED_MAX];
    uint32_t len = track_names_encode(names, value, sizeof value);
    if (settings && len)
        dk_settings_put(settings, TRACK_NAMES_KEY, value, len);
}

static void renamed(void *arg, const char *text)
{
    (void)arg;
    if (track_names_rename(names, editing, text) == 0)
        save();
}

static void open_naming(void)
{
    static char title[TITLE_MAX];
    char number[3];
    track_text_number(number, grid_cursor_track(&cursor));
    const char *head = "TRACK ", *tail = " NAME";
    uint32_t at = 0;
    for (const char *s = head; *s; s++)
        title[at++] = *s;
    for (const char *s = number; *s; s++)
        title[at++] = *s;
    for (const char *s = tail; *s; s++)
        title[at++] = *s;
    title[at] = 0;
    editing = grid_cursor_track(&cursor);
    const dk_ui_text_input_desc desc = {
        .title = title,
        .initial = track_names_name_of(names, editing),
        .max_len = TRACK_NAME_MAX,
        .done = renamed,
    };
    dk_ui_text_input(ui, &desc);
}

static void draw(void *arg, const dk_canvas *canvas)
{
    (void)arg;
    manager_screen screen;
    char line[TRACK_TEXT_LINE_MAX];
    manager_fill(&screen, line, names, grid_cursor_track(&cursor));
    manager_screen_draw(canvas, &screen);
}

/* TRIG jumps, the arrows move, YES renames; the release and repeat of a key it uses are its own too. NO (unused) and the other keys are the pool's defaults. */
static int32_t input(void *arg, const dk_input_event *e)
{
    (void)arg;
    if (e->kind != DK_INPUT_KEY)
        return 0;
    dk_key k = (dk_key)e->control;
    int32_t used = (k >= DK_KEY_TRIG1 && k < DK_KEY_TRIG1 + cursor.count) || k == DK_KEY_LEFT ||
                   k == DK_KEY_RIGHT || k == DK_KEY_UP || k == DK_KEY_DOWN || k == DK_KEY_YES;
    if (!(e->flags & DK_INPUT_FLAG_DOWN))
        return used;
    if (k >= DK_KEY_TRIG1 && k < DK_KEY_TRIG1 + cursor.count)
        grid_cursor_jump(&cursor, k - DK_KEY_TRIG1);
    else if (k == DK_KEY_LEFT)
        grid_cursor_move(&cursor, GRID_LEFT);
    else if (k == DK_KEY_RIGHT)
        grid_cursor_move(&cursor, GRID_RIGHT);
    else if (k == DK_KEY_UP)
        grid_cursor_move(&cursor, GRID_UP);
    else if (k == DK_KEY_DOWN)
        grid_cursor_move(&cursor, GRID_DOWN);
    else if (k == DK_KEY_YES)
        open_naming();
    return used;
}

static void closed(void *arg)
{
    (void)arg;
    view = 0;
}

void manager_view_init(dk_ui *ui_handle, track_names *track_names_state,
                       dk_settings *settings_handle)
{
    ui = ui_handle;
    names = track_names_state;
    settings = settings_handle;
    view = 0;
    grid_cursor_init(&cursor, names->count);
}

void manager_view_open(void *arg)
{
    (void)arg;
    if (!ui)
        return;
    if (view)
        return;
    grid_cursor_init(&cursor, names->count);
    grid_cursor_jump(&cursor, active_track_or_first());
    const dk_ui_view_desc desc = {
        .size = sizeof desc, .id = "manager", .draw = draw, .input = input, .closed = closed};
    view = dk_ui_view_open(ui, &desc);
}
