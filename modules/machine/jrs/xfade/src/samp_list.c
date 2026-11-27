/* The SAMP list of XFADE: the stock SAMP flow (Digitakt II manual 9.7) over the module's 16-slot pool, on a module screen
   (dk_ui_view_open, <dk/platform/ui.h>) that the click on SAMP opens.

     UP, DOWN        move the outline (the list opens on the track's SAMP value, marked with '>')
     YES             SAMP of the track becomes the outlined slot (dk_param_set), the list closes
     NO              the list closes, nothing changes
     FUNC + YES      the +Drive browser for the outlined slot: the SDK picker's slot list on that slot, where YES opens the browser and YES on a
                     file loads it into the slot and sets SAMP to it (sdk/src/sample/picker.c)
     TRIG keys       taken while the list is open (no preview: the SDK has no audition call)

   The list holds the keys, so the page sees none and the click flow of dk_param_get/dk_param_set lasts until it closes. Upstream SDK limits
   (README.md "SAMP"): no callback reaches the module for a turn of a PARAM knob and dk_param_set works only in a click flow, so the list opens
   on the click, not on a turn of D, and scrolls with UP/DOWN. */
#include "samp_list.h"
#include <dk/core/path.h>
#include <dk/chooser/logic.h>
#include <dk/platform/param.h>
#include <dk/sample/picker.h>
#include "xfade_params.h"

#define SLOTS 16
#define ROW_H 9
#define ROWS 6
#define TITLE_H 9

static dk_sample_pool *g_pool;
static dk_ui *g_ui;
static dk_ui_view *g_view;
static uint32_t g_track;
static int32_t g_current; /* the track's SAMP when the list opened, -1: unknown */
static int32_t g_cursor;
static int32_t g_top;    /* the first row shown */
static int g_func;       /* FUNC is held */
static char g_path[256]; /* a pool path (at most 255 bytes) */

static void list_draw(void *arg, const dk_canvas *c);
static int32_t list_key(void *arg, dk_key key, uint32_t flags);
static void list_closed(void *arg);

static const dk_ui_view_desc list_desc = {
    .flags = 0, .draw = list_draw, .key = list_key, .closed = list_closed, .arg = 0};

void samp_list_init(dk_sample_pool *pool, dk_ui *ui)
{
    g_pool = pool;
    g_ui = ui;
    g_view = 0;
}

void samp_list_fini(void)
{
    if (g_view)
        dk_ui_view_close(g_view);
    g_view = 0;
    g_pool = 0;
    g_ui = 0;
}

void samp_list_open(uint32_t track)
{
    int32_t raw;
    if (!g_pool || !g_ui || g_view)
        return;
    raw = dk_param_get(track, XFADE_P_SAMP);
    g_track = track;
    g_current = DK_PARAM_IS_ERROR(raw) || raw < 0 ? -1 : (int32_t)(raw >> 8);
    g_cursor = g_current < 0 ? 0 : g_current;
    g_top = g_cursor < ROWS ? 0 : g_cursor - ROWS + 1;
    g_func = 0;
    g_view = dk_ui_view_open(g_ui, &list_desc);
}

/* One row as the SDK picker writes it (dk_sample_pool_row_text): "02>NAME S 1.2s", '>' on the track's current slot, "02 -" for an empty one. */
static void row_text(char *out, int32_t slot)
{
    int32_t st = dk_sample_pool_status(g_pool, (uint32_t)slot);
    dk_sample_info info = {0, 0, 0, 0};
    const char *name = "";
    if (st == DK_SAMPLE_READY && dk_sample_pool_info(g_pool, (uint32_t)slot, &info) < 0)
        info.frames = info.rate = info.channels = 0;
    if (st != DK_SAMPLE_UNUSED &&
        dk_sample_pool_path(g_pool, (uint32_t)slot, g_path, sizeof g_path) >= 0)
        name = dk_path_leaf(g_path);
    dk_sample_pool_row_text(out, slot, slot == g_current, st, name, info.frames, info.rate,
                            info.channels);
}

static void list_draw(void *arg, const dk_canvas *c)
{
    char text[24];
    (void)arg;
    c->fill_rect(0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    c->text(4, 1, "SAMPLES");
    c->invert_rect(0, 0, (int32_t)c->width - 1, TITLE_H - 2);
    for (int32_t r = 0; r < ROWS && g_top + r < SLOTS; r++) {
        int32_t slot = g_top + r, y = TITLE_H + 1 + r * ROW_H;
        row_text(text, slot);
        c->text(4, y + 1, text);
        if (slot == g_cursor)
            c->frame_rect(1, y - 1, (int32_t)c->width - 2, y + ROW_H - 2, 1);
    }
}

static void move(int32_t d)
{
    int32_t next = g_cursor + d;
    if (next < 0 || next >= SLOTS)
        return; /* clamps, as the stock list */
    g_cursor = next;
    if (g_cursor < g_top)
        g_top = g_cursor;
    if (g_cursor >= g_top + ROWS)
        g_top = g_cursor - ROWS + 1;
}

static void picked(void *arg, int32_t index)
{
    (void)arg;
    if (dk_param_set(g_track, XFADE_P_SAMP, index << 8) == DK_PARAM_E_HELD)
        dk_ui_toast(g_ui, "RELEASE TRIG TO SET SAMP");
}

static int32_t list_key(void *arg, dk_key key, uint32_t flags)
{
    int down = (flags & DK_UI_KEY_DOWN) != 0;
    int32_t rc;
    (void)arg;
    if (key == DK_KEY_FUNC) {
        g_func = down;
        return 1;
    }
    if (key >= DK_KEY_TRIG1 && key <= DK_KEY_TRIG16)
        return 1;
    if (!down)
        return key == DK_KEY_UP || key == DK_KEY_DOWN || key == DK_KEY_YES || key == DK_KEY_NO;
    switch (key) {
    case DK_KEY_UP:
        move(-1);
        return 1;
    case DK_KEY_DOWN:
        move(1);
        return 1;
    case DK_KEY_NO:
        dk_ui_view_close(g_view);
        return 1;
    case DK_KEY_YES:
        if (g_func) {
            int32_t slot = g_cursor;
            dk_ui_view_close(g_view);
            dk_sample_picker_open_pool(slot, picked, 0);
            return 1;
        }
        rc = dk_param_set(g_track, XFADE_P_SAMP, g_cursor << 8);
        if (rc == DK_PARAM_E_HELD)
            dk_ui_toast(g_ui, "RELEASE TRIG TO SET SAMP");
        else if (rc < 0)
            dk_ui_toast(g_ui, "SAMP NOT SET");
        dk_ui_view_close(g_view);
        return 1;
    default:
        return 0;
    }
}

static void list_closed(void *arg)
{
    (void)arg;
    g_view = 0;
}
