/* manager_screen: see manager_screen.h. Layout for 128 x 64: the title and the two grid rows in the stock font (glyphs 6 pixels high; a bar under named tracks),
 * then "TRACK NN" in the small font and the name in the large font (or "-"), and the key line at the bottom; the right-aligned text uses `text_width`. */
#include "manager_screen.h"

#include <dk/platform/input_event.h>
#include <dk/platform/settings.h>

/* a chain of key tests would become a PC-relative jump table, which is not ColdFire code the packer accepts */
#pragma GCC optimize("no-jump-tables")

#include "active_track.h"
#include "grid_cursor.h"
#include "name_line.h"
#include "track_text.h"

#define MARGIN 4
#define CELL_W                                                                                     \
    14 /* two digits are at most 12 pixels wide in the stock font; the gap between cells is what is left */
#define ROW_GAP 3 /* between the glyph rows of the grid, with room for the bar under a number */
#define TITLE_Y 0
#define GRID_Y (TM_GLYPH_H + 5)     /* below the title */
#define BAR_OFFSET (TM_GLYPH_H + 1) /* from the top of the number to the bar under it */
#define SELECTED_GAP 4              /* above the "TRACK NN" line */
#define NAME_GAP 1                  /* between that line and the large name */
#define KEYS_Y_FROM_BOTTOM (TM_GLYPH_H + 1)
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
    canvas->text(canvas, MARGIN, TITLE_Y, "TRACK MANAGER");
    for (uint32_t t = 0; t < cursor.count; t++) {
        char number[3];
        track_text_number(number, t);
        int32_t x = MARGIN + (int32_t)(t % GRID_COLUMNS) * CELL_W;
        int32_t y = GRID_Y + (int32_t)(t / GRID_COLUMNS) * (TM_GLYPH_H + ROW_GAP);
        canvas->text(canvas, x, y, number);
        int32_t w = canvas->text_width(canvas, number);
        if (track_names_name_of(names, t)[0])
            canvas->fill_rect(canvas, x, y + BAR_OFFSET, x + w - 1, y + BAR_OFFSET, 1);
        if (t == grid_cursor_track(&cursor))
            canvas->invert_rect(canvas, x - 1, y - 1, x + w, y + TM_GLYPH_H);
    }
    uint32_t track = grid_cursor_track(&cursor);
    char label[9];
    track_text_label(label, track);
    int32_t keys_y = (int32_t)canvas->height - KEYS_Y_FROM_BOTTOM;
    int32_t name_y = keys_y - SELECTED_GAP - NAME_LINE_H_ROWS;
    int32_t label_y = name_y - NAME_GAP - TM_GLYPH_H;
    canvas->text(canvas, MARGIN, label_y, label);
    name_line_draw(canvas, MARGIN, name_y, (int32_t)canvas->width - 2 * MARGIN,
                   track_names_name_of(names, track));
    const char *exit_text = "[NO] EXIT";
    canvas->text(canvas, MARGIN, keys_y, "[YES] RENAME");
    canvas->text(canvas, (int32_t)canvas->width - MARGIN - canvas->text_width(canvas, exit_text),
                 keys_y, exit_text);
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

void manager_screen_init(dk_ui *ui_handle, track_names *track_names_state,
                         dk_settings *settings_handle)
{
    ui = ui_handle;
    names = track_names_state;
    settings = settings_handle;
    view = 0;
    grid_cursor_init(&cursor, names->count);
}

void manager_screen_open(void *arg)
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
